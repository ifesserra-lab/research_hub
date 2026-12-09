# Quickstart: Validação do Registro de Operações de Curadoria (Issue #5 — 2/5)

**Feature**: `045-curation-operations-log`  
**Date**: 2026-12-09  
**Contracts**: [curation-operations.md](./contracts/curation-operations.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Migração `011_horizon_curation_operations.sql` (`db.rs`)**: tabela `hv2_curation_operations` e índices criados em banco novo e migrado da versão 10.
- **Domínio de curadoria (`curation_domain.rs`)**:
  - Edição de campo escalar grava `set_field` com `op_id` UUID v4 válido, `entity_type` canônico (`person`), `horizon_id`, `old_value`, `new_value`, `reason`, `author`, `created_at` UTC ISO 8601 (`Z`) e `status = 'pending'`.
  - Motivo vazio ou registro sem `horizon_id` falha com `Validation` sem alterar o banco.
  - Edição sem mudanças efetivas não grava operação.
  - Segunda edição no mesmo campo enquanto `pending` consolida preservando `old_value` original do ZIP (e remove a operação se voltar ao valor original).
  - Edição de campo relacional (`campus`, `research_group`, `organization`) grava `horizon_id` de destino em `new_value` e `horizon_id` anterior em `old_value`, rejeitando destino sem `horizon_id`.
  - `list_operations` filtra por status e calcula contadores exatos.
  - `undo_pending_operation` restaura `old_raw_value` no registro local e remove a operação `pending`; rejeita desfazer `sent`/`applied`/`conflict`.
  - Reimportar `exports_canonical.zip` preserva 100% das linhas em `hv2_curation_operations`.

## 2. Validação do Front-end (`Vitest` + Build)

```bash
npm --prefix frontend test && npm --prefix frontend run build
```

Cenários cobertos:
- `api.test.js`: rotas `/horizon-v2/curation/operations`, `DELETE /horizon-v2/curation/operations/:opId`, `/horizon-v2/curation/relational-options` e extração de `_curation_reason` em `PUT /horizon-v2/:entity/:id`.
- `EntityForm.test.jsx`: obrigatoriedade de `reason` no Horizon v2, seletor relacional para `campus`/`research_group`/`organization` e ausência desses controles no Horizon legado.
- `CurationOperationsPage.test.jsx`: listagem, filtros por status com contadores, botão **Desfazer** apenas para `pending` e atualização após desfazer.
