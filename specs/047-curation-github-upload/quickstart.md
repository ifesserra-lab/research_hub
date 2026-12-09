# Quickstart: Validação do Envio de `horizon_curations.json` (Issue #7 — 4/5)

**Feature**: `047-curation-github-upload`  
**Date**: 2026-12-09  
**Contracts**: [curation-github-upload.md](./contracts/curation-github-upload.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Validação spec 046 e LGPD (`curation_domain.rs`)**:
  - Aceita os 6 pares `set_field` permitidos (`person.campus`, `research_group.campus`, `initiative.campus` com `campus:*`; `person.name`, `organization.name`; `initiative.status` nos 5 valores canônicos) e `merge` em `person`/`organization`/`research_group`.
  - Rejeita campo fora da lista (ex.: `person.birthday`), campus sem prefixo `campus:`, status inválido (`"Ativo"`), CPF, telefone e e-mail em `new_value`/`old_value`/`reason`, sem gerar falso positivo em anos (`2024`), portarias (`123/2024`) ou IDs Lattes de 16 dígitos.
  - Sanitiza `author` (`admin@admin.com` → `admin`) e serializa `{"format_version": 1, "operations": [...]}` ordenado por `created_at` com união por `op_id` contra um arquivo remoto pré-existente.
- **Configuração e caminho (`sync_domain.rs`)**:
  - `validate_path("horizon_v2", ...)` exige `.json`; `effective_project_config("horizon_v2", ...)` assume `data/curation/horizon_curations.json` quando vazio ou `.zip`.
- **Upload via `wiremock` (`sync_github.rs`)**:
  - Publica apenas `data/curation/horizon_curations.json` em nova branch (mesclando com arquivo remoto quando existe) e promove `pending → sent` somente após sucesso.
  - Falha HTTP/403/500 mantém operações em `pending`.
  - Bloqueia envio quando não há operações `pending` ou quando alguma operação falha na validação spec 046 / LGPD (zero requisições HTTP de escrita).

## 2. Validação do Front-end (`Vitest` + Build)

```bash
npm --prefix frontend test && npm --prefix frontend run build
```

Cenários cobertos:
- `SyncPanel.test.jsx`: placeholder `data/curation/horizon_curations.json` no `horizon_v2` e confirmação exibindo contagem de operações enviadas.
- `CurationOperationsPage.test.jsx`: link rápido `"Enviar correções ao GitHub"` visível quando há operações `pending`.
