# Implementation Plan: Fusão de Duplicatas como Operação `merge` por `horizon_id`

**Branch**: `046-curation-merge-operation` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/046-curation-merge-operation/spec.md` (Issue #6 — Curadoria como fonte de verdade 3/5)

## Summary

Estender o módulo `src-tauri/src/curation_domain.rs` e o comando `hv2_merge_entities` para que toda fusão de duplicatas na aba Horizon v2 (restrita às entidades aceitas pelo `horizon_etl`: `person`, `organization` e `research_group`) valide previamente `reason` obrigatório e `horizon_id` de todos os registros envolvidos, aplique a fusão local via `special::hv2_merge`, e grave uma operação `merge` (`keep_horizon_id`, `merged_horizon_ids`, `reason`, `author`, `created_at` UTC, `status = pending`) na tabela `hv2_curation_operations` sem tocar em `horizon_ids_canonical.json` nem `horizon_id_aliases_canonical.json`. Atualizar `undo_pending_operation` para permitir cancelar `merge` `pending`, exigir motivo no `MergeModal.jsx` (apenas Horizon v2) e exibir operações `merge` na tela `/horizon/curadoria`.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `rusqlite = "0.32"`, `serde_json = "1.0"`, `tauri = "2.11.3"`, React/Vitest — **nenhuma nova dependência e nenhuma nova migração SQLite**  
**Storage**: Reuso direto da tabela `hv2_curation_operations` (migração `011`)  
**Testing**: `cargo test` (unitários + integração em SQLite em memória) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Validação pré-fusão e gravação local em <20 ms  
**Constraints**: Nunca alterar `horizon_ids_canonical.json` nem `horizon_id_aliases_canonical.json`; zero impacto no Horizon legado e demais abas; `author` obtido exclusivamente da sessão autenticada em Rust  
**Scale/Scope**: Extensão de `curation_domain.rs` e `commands.rs` em Rust, ajuste em `api.js`, `MergeModal.jsx`, `EntityTable.jsx`, `EntityPage.jsx` e `CurationOperationsPage.jsx`

## Constitution Check

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes escritos primeiro para `curation_domain.rs`, `api.test.js`, `MergeModal.test.jsx` e `CurationOperationsPage.test.jsx`. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Horizon legado permanece intocado; `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json` permanecem byte a byte intactos. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Cobertura automatizada completa em `cargo test` e `Vitest`. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Fusão direta do Admin continua aplicando resultado imediato na base local. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | 100% offline sobre SQLite embarcado. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Validação de entidades aceitas, `reason`, `horizon_id`, gravação de `merge` e cancelamento `pending` residem integralmente em `src-tauri/src/curation_domain.rs`; comunicação IPC única via `frontend/src/services/api.js`. |

## Project Structure

### Documentation (this feature)

```text
specs/046-curation-merge-operation/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── curation-merge.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/src/
├── curation_domain.rs          # apply_merge_with_curation, keep_horizon_id/merged_horizon_ids em CurationOperation, undo de merge pending
└── commands.rs                 # Atualizar hv2_merge_entities para aceitar reason e delegar a curation_domain::apply_merge_with_curation

frontend/src/
├── services/api.js             # Encaminhar reason em POST /horizon-v2/merge/:entity
└── components/
    ├── MergeModal.jsx          # Campo obrigatório "Motivo da fusão" quando requireReason=true
    ├── EntityTable.jsx         # Repassar requireReason={requireMergeReason} para MergeModal
    ├── EntityPage.jsx          # Passar requireMergeReason={apiPrefix === '/horizon-v2'} e encaminhar reason no handleMerge
    └── CurationOperationsPage.jsx  # Renderizar operações merge (keep_horizon_id + merged_horizon_ids) e aviso de reimportação ao cancelar
```

## Complexity Tracking

Nenhuma violação da constituição a justificar.
