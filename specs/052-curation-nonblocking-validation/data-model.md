# Data Model: Curadoria Não Bloqueante para Campos Não Aceitos e Operações Inválidas

**Feature**: `052-curation-nonblocking-validation`  
**Date**: 2026-12-10

## Persisted Tables

Nenhuma migração de schema SQLite é necessária. A tabela `hv2_curation_operations` (criada na migração 012) já possui todas as colunas necessárias (`op_id`, `op`, `entity_type`, `horizon_id`, `target_route`, `field`, `old_value`, `new_value`, `old_raw_value`, `merged_horizon_ids_json`, `reason`, `author`, `created_at`, `status`, `report_outcome`, `report_reason`, `report_source_value`, `updated_at`).

## Domain & IPC Structures

### `SkippedCurationOperation` (Rust `curation_domain.rs` → JSON via `UploadResult`)
| Field | Type | Description |
|-------|------|-------------|
| `op_id` | `String` | UUID da operação `pending` retida localmente |
| `summary` | `String` | Resumo legível (ex.: `person.resume (person:123)` ou `merge person:123`) |
| `reason` | `String` | Motivo da rejeição pré-envio (spec 046 ou barreira LGPD) |

### `UploadResult` (Rust `sync_github.rs` — extensão compatível)
| Field | Type | Description |
|-------|------|-------------|
| `sent_operations` | `Option<usize>` | Quantidade de operações `pending` válidas promovidas para `sent` |
| `skipped_operations` | `Vec<SkippedCurationOperation>` | Lista de operações `pending` inválidas ignoradas no envio (omitida do JSON quando vazia) |

## State Transitions (`hv2_curation_operations.status`)

1. **Edição em `hv2_*` (`apply_set_field_edit`)**:
   - Campo ∈ 6 aceitos pelo `horizon_etl` (`person.campus`, `research_group.campus`, `initiative.campus`, `person.name`, `organization.name`, `initiative.status`) → Atualiza `hv2_*` + cria/consolida operação `pending`.
   - Demais campos (ou `entity_type == "advisorship"`) → Atualiza apenas `hv2_*` localmente; não cria nem altera linha em `hv2_curation_operations`.
2. **Envio ao GitHub (`upload_horizon_v2_curation_with_options`)**:
   - Apenas linhas com `status == "pending"` são validadas (`validate_operation_for_etl`).
   - `pending` válida → incluída em `horizon_curations.json` (unida com o remoto por `op_id`) e promovida para `sent` após commit confirmado.
   - `pending` inválida → retida localmente com `status == "pending"` e retornada em `skipped_operations`.
   - `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded` → nunca revalidadas nem bloqueiam o envio.
3. **Desfazimento / Descarte (`undo_pending_operation`)**:
   - `pending` → desfaz restauração de `old_raw_value` (quando `set_field`) e remove linha.
   - `invalid` → remove linha de `hv2_curation_operations` localmente sem alterar `hv2_*`.
