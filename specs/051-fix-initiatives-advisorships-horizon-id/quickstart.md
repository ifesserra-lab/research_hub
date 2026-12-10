# Quickstart: Validação de `horizon_id` em `initiatives` e `advisorships` (Issue #14)

**Feature**: `051-fix-initiatives-advisorships-horizon-id`  
**Date**: 2026-12-10  
**Contracts**: [horizon-id-mapping.md](./contracts/horizon-id-mapping.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Importação (`import.rs`):**
  - `hv2_initiatives` com projeto (`initiative:...`) e orientação (`advisorship:...`) recebe ambos os `horizon_id`s do `horizon_ids_canonical.json`.
  - `hv2_advisorships` com linhas cujo `id` está no catálogo como `initiative` recebe `initiative:...`, reportando apenas ausências reais no `HorizonIdImportReport`.
- **Curadoria (`curation_domain.rs`):**
  - Edição em `advisorships` com `horizon_id = "initiative:sigpesq-pj:3521"` grava operação com `entity_type = "initiative"`.
  - Edição em `initiatives` com `horizon_id = "advisorship:sigpesq-pt:5016-2210"` atualiza a base local sem exigir `reason` e sem gravar operação em `hv2_curation_operations`.

## 2. Validação Front-end (`Vitest` + Build)

```bash
npm --prefix frontend test && npm --prefix frontend run build
```

Cenários cobertos:
- `EntityForm.test.jsx`: registro `advisorship:...` exibe o aviso de edição apenas local e permite salvar sem preencher `reason`.
