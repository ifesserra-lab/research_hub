# Data Model: Fusão de Duplicatas como Operação `merge` por `horizon_id`

**Feature**: `046-curation-merge-operation` (Issue #6 — Curadoria como fonte de verdade 3/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

Nenhuma nova migração SQLite é necessária. A operação `merge` utiliza integralmente a tabela `hv2_curation_operations` criada na migração `011`.

## 1. Mapeamento da Operação `merge` em `hv2_curation_operations`

| Coluna SQLite | Valor gravado para `op = 'merge'` |
|---------------|------------------------------------|
| `op_id` | UUID v4 único (RFC 4122) |
| `op` | `'merge'` |
| `entity_type` | `'person'` (`researchers`/`students`), `'organization'` (`organizations`) ou `'research_group'` (`groups`) |
| `horizon_id` | `keep_horizon_id` (identidade do registro mantido) |
| `target_route` | Rota Horizon v2 de origem (`"researchers"`, `"students"`, `"organizations"`, `"groups"`) |
| `field` | `NULL` |
| `old_value` | `NULL` |
| `new_value` | `NULL` |
| `old_raw_value` | `NULL` |
| `merged_horizon_ids_json` | Array JSON serializado dos `horizon_id` absorvidos (ex.: `["person:lattes:20","person:lattes:30"]`) |
| `reason` | Motivo livre obrigatório informado pelo curador |
| `author` | Username do administrador autenticado na sessão local |
| `created_at` | Timestamp UTC ISO 8601 (`YYYY-MM-DDTHH:MM:SSZ`) |
| `status` | `'pending'` |
| `updated_at` | Timestamp UTC ISO 8601 |

## 2. Representação Serializada (`CurationOperation`)

Para `op == "merge"`, `CurationOperation` inclui os campos opcionais:
- `keep_horizon_id: Option<String>` → `Some(horizon_id.clone())`
- `merged_horizon_ids: Option<Vec<String>>` → `Some(vec![...])` (desserializado de `merged_horizon_ids_json`)

## 3. Regras de Validação Pré-Fusão (`apply_merge_with_curation`)

Todas executadas antes de qualquer modificação na base local:
1. `entity_type` ∈ `{"person", "organization", "research_group"}` → caso contrário `AppError::Validation`.
2. `reason.trim()` não vazio → caso contrário `AppError::Validation`.
3. `source_ids.len() >= 2` e todos distintos → caso contrário `AppError::Validation`.
4. Registro `source_ids[0]` existe e possui `horizon_id` não vazio (`keep_horizon_id`) → caso contrário `AppError::Validation`.
5. Todos os registros `source_ids[1..]` existem e possuem `horizon_id` não vazio → caso contrário `AppError::Validation`.
6. Lista deduplicada `merged_horizon_ids` é não vazia e não contém `keep_horizon_id` → caso contrário `AppError::Validation`.
