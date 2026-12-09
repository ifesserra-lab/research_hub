# Quickstart: Validação da Operação `merge` na Curadoria (Issue #6 — 3/5)

**Feature**: `046-curation-merge-operation`  
**Date**: 2026-12-09  
**Contracts**: [curation-merge.md](./contracts/curation-merge.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- Fundir A e B (`researchers`, `organizations`, `groups`) com `reason` válido aplica a fusão local e grava operação `merge` com `keep_horizon_id = A`, `merged_horizon_ids = [B]`, `entity_type` canônico (`person`/`organization`/`research_group`), `author`, `created_at` UTC e `status = 'pending'`.
- Fusão múltipla (A mantém, B e C absorvidos) grava `merged_horizon_ids = [B, C]`.
- Rejeita antes de alterar o banco: `reason` vazio, entidade não permitida (ex.: `articles`/`awards`/`campuses`), registro mantido ou absorvido sem `horizon_id`, ou `keep_horizon_id` repetido em `merged_horizon_ids`.
- `undo_pending_operation` cancela/remove operação `merge` `pending` e rejeita `merge` com status `sent`/`applied`.
- `build_horizon_v2_archive` preserva `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json` byte a byte intactos após fusão local.

## 2. Validação do Front-end (`Vitest` + Build)

```bash
npm --prefix frontend test && npm --prefix frontend run build
```

Cenários cobertos:
- `api.test.js`: `POST /horizon-v2/merge/:entity` repassa `reason` para `hv2_merge_entities`.
- `MergeModal.test.jsx`: quando `requireReason` está ativo, exige preenchimento de motivo da fusão e passa `reason` no callback `onMerge`.
- `CurationOperationsPage.test.jsx`: exibe operações `merge` com `keep_horizon_id` e `merged_horizon_ids`, filtros/contadores e cancelamento `pending` com aviso de reimportação.
