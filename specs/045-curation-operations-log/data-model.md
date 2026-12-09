# Data Model: Registro de Correções como Operações de Curadoria (`set_field`)

**Feature**: `045-curation-operations-log` (Issue #5 — Curadoria como fonte de verdade 2/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Nova Tabela SQLite (`011_horizon_curation_operations.sql`)

### `hv2_curation_operations`

Isolada das 15 tabelas `hv2_*` importadas (não é limpa ao reimportar `exports_canonical.zip`).

| Coluna | Tipo SQLite | Restrições | Descrição |
|--------|-------------|------------|-----------|
| `op_id` | `TEXT` | `PRIMARY KEY` | UUID v4 único (RFC 4122) |
| `op` | `TEXT` | `NOT NULL`, `CHECK (op IN ('set_field', 'merge'))` | Tipo da operação (`'set_field'` nesta entrega) |
| `entity_type` | `TEXT` | `NOT NULL` | `entity_type` canônico do `horizon_etl` (`"person"`, `"research_group"`, `"initiative"`, etc.) |
| `horizon_id` | `TEXT` | `NOT NULL` | Identidade estável do registro alvo |
| `target_route` | `TEXT` | `NOT NULL` | Rota `hv2_*` de origem (ex.: `"researchers"`, `"students"`) para restauração local no Desfazer |
| `field` | `TEXT` | `NULL` | Nome do campo editado (obrigatório quando `op = 'set_field'`) |
| `old_value` | `TEXT` | `NULL` | Valor original do campo no ZIP importado (ou `horizon_id` original em campos relacionais) |
| `new_value` | `TEXT` | `NULL` | Novo valor definido pelo curador (ou `horizon_id` do registro apontado em campos relacionais) |
| `old_raw_value` | `TEXT` | `NULL` | Representação bruta original na coluna SQLite `hv2_*` para restauração fiel no Desfazer |
| `merged_horizon_ids_json` | `TEXT` | `NULL` | Reservado para operações `merge` (Issue #6) |
| `reason` | `TEXT` | `NOT NULL` | Motivo livre obrigatório informado pelo curador |
| `author` | `TEXT` | `NOT NULL` | Username do administrador autenticado na sessão local |
| `created_at` | `TEXT` | `NOT NULL` | Timestamp UTC ISO 8601 (`YYYY-MM-DDTHH:MM:SSZ`) |
| `status` | `TEXT` | `NOT NULL DEFAULT 'pending'`, `CHECK (...)` | `'pending'`, `'sent'`, `'applied'`, `'conflict'` (e outcomes futuros: `'already_matched'`, `'invalid'`, `'missing_record'`, `'superseded'`) |
| `report_outcome` | `TEXT` | `NULL` | Reservado para `curation_report.json` (Issue #8) |
| `report_reason` | `TEXT` | `NULL` | Reservado para `curation_report.json` (Issue #8) |
| `report_source_value` | `TEXT` | `NULL` | Reservado para `curation_report.json` (Issue #8) |
| `updated_at` | `TEXT` | `NOT NULL` | Última atualização UTC ISO 8601 |

Índices:
- `idx_hv2_curation_ops_status ON hv2_curation_operations (status)`
- `idx_hv2_curation_ops_entity_hid ON hv2_curation_operations (entity_type, horizon_id)`
- `idx_hv2_curation_ops_created_at ON hv2_curation_operations (created_at)`

## 2. Mapa de Campos Relacionais (`RELATIONAL_FIELDS`)

| Campo editável | Tabela de destino (`hv2_*`) | Rota (`target`) | `entity_type` de destino |
|----------------|-----------------------------|-----------------|--------------------------|
| `campus` | `hv2_campuses` | `campuses` | `campus` |
| `research_group` | `hv2_research_groups` | `groups` | `research_group` |
| `organization` | `hv2_organizations` | `organizations` | `organization` |

## 3. Transições de Estado e Regras de Validação

1. **Edição de campo (`apply_set_field_edit`)**:
   - `reason.trim()` vazio → erro `Validation` (bloqueia antes de qualquer escrita).
   - Registro editado sem `horizon_id` → erro `Validation`.
   - Campo relacional apontando para destino sem `horizon_id` → erro `Validation`.
   - Nenhum campo alterado → no-op (retorna registro sem gravar operação).
   - Já existe operação `pending` para `(entity_type, horizon_id, field)`:
     - Se `new_value == existing.old_value`: remove a operação `pending`.
     - Caso contrário: atualiza `new_value`, `reason`, `author`, `created_at`, `updated_at`, preservando `old_value` e `old_raw_value`.
   - Não existe operação `pending` para `(entity_type, horizon_id, field)`:
     - Insere nova operação com `status = 'pending'`.
2. **Desfazer (`undo_pending_operation`)**:
   - Apenas operações com `status = 'pending'` podem ser desfeitas; qualquer outro status retorna `Validation`.
   - Restaura a coluna `field` na tabela `hv2_*` (identificada por `target_route` + `horizon_id`) para `old_raw_value` e remove a linha de `hv2_curation_operations` atomicamente.
