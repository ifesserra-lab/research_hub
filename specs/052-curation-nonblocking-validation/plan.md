# Implementation Plan: Curadoria Não Bloqueante para Campos Não Aceitos e Operações Inválidas

**Branch**: `052-curation-nonblocking-validation` | **Date**: 2026-12-10 | **Spec**: [spec.md](file:///home/thiagodeps/researchhub_leds/research_hub/specs/052-curation-nonblocking-validation/spec.md)

**Input**: Feature specification from `/specs/052-curation-nonblocking-validation/spec.md`

## Summary

Impedir que edições em campos não aceitos pelo `horizon_etl` (spec 046) ou operações legadas/inválidas travem o envio das demais correções de curadoria na aba Horizon (Issue #12):
1. Em `apply_set_field_edit` (`src-tauri/src/curation_domain.rs`), atualizar sempre todas as colunas alteradas na base local `hv2_*`, mas gravar operações em `hv2_curation_operations` (e exigir `reason`) apenas para os 6 campos aceitos pelo `horizon_etl`.
2. No envio ao GitHub (`upload_horizon_v2_curation_with_options` / `build_curations_json`), validar exclusivamente operações `pending`, particionando em válidas e inválidas (`SkippedCurationOperation`), enviando todas as `pending` válidas sem bloquear pelas inválidas ou históricas (`sent`, `applied`, `invalid`, etc.) e retornando `skipped_operations` no `UploadResult`.
3. Permitir descartar localmente operações com status `invalid` em `undo_pending_operation` e na tela `/horizon/curadoria`, além de exibir o aviso discreto de campos sincronizáveis no `EntityForm` e as operações ignoradas no `SyncPanel`.

## Technical Context

**Language/Version**: Rust (edition 2021) + JavaScript/React (Astro + React 18)  
**Primary Dependencies**: Tauri 2.0, `rusqlite` (bundled), `serde` / `serde_json`, `reqwest`, Tailwind CSS  
**Storage**: SQLite em arquivo único (`hv2_curation_operations` sem alteração de schema)  
**Testing**: `cargo test` (unitário/integração Rust + wiremock) e `npm --prefix frontend test` (Vitest + Testing Library)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: desktop-app (núcleo Rust em `src-tauri/` + interface estática em `frontend/`)  
**Performance Goals**: Validação em memória instantânea antes de qualquer chamada de rede ao GitHub  
**Constraints**: Toda lógica de negócio em `src-tauri/src/`; fronteira IPC única em `frontend/src/services/api.js`; TDD obrigatório  
**Scale/Scope**: 6 arquivos-alvo principais (2 em `src-tauri/src/`, 3 componentes React + seus arquivos de teste)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. TDD Obrigatório**: PASS — testes Rust (`curation_domain`, `sync_github`) e Vitest (`EntityForm.test.jsx`, `SyncPanel.test.jsx`, `CurationOperationsPage.test.jsx`) serão escritos antes da implementação.
- **II. Paridade Funcional Antes de Melhoria**: PASS — correção explícita de defeito declarado na spec da Issue #12 sem quebrar fluxos existentes.
- **III. Testes Rigorosos**: PASS — cobertura automatizada em `cargo test` (incluindo SQLite em memória e mock HTTP) e `Vitest`.
- **IV. CRUD Completo e Operações Diretas**: PASS — edição local preservada para todos os campos e descarte direto de operações `invalid`.
- **V. Aplicação Desktop Local e Autocontida**: PASS — nenhuma dependência externa ou servidor local adicionado.
- **VI. Lógica de Negócio em Rust**: PASS — particionamento, validação spec 046/LGPD, persistência e descarte residem exclusivamente em `src-tauri/src/curation_domain.rs` e `src-tauri/src/sync_github.rs`; nenhuma regra SQL ou de validação crítica duplicada fora da fronteira `api.js`.

## Project Structure

### Documentation (this feature)

```text
specs/052-curation-nonblocking-validation/
├── plan.md              # This file (/speckit-plan command output)
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── curation-nonblocking-api.md
└── tasks.md             # Phase 2 output (/speckit-tasks command)
```

### Source Code (repository root)

```text
src-tauri/src/
├── curation_domain.rs
└── sync_github.rs

frontend/src/components/
├── EntityForm.jsx
├── EntityForm.test.jsx
├── CurationOperationsPage.jsx
├── CurationOperationsPage.test.jsx
├── SyncPanel.jsx
└── SyncPanel.test.jsx
```

**Structure Decision**: Estrutura desktop Tauri 2.0 existente — alterações estritamente localizadas no domínio de curadoria (`curation_domain.rs`), orquestração GitHub (`sync_github.rs`) e nos três componentes React de formulário, fila e envio, mantendo `frontend/src/services/api.js` inalterado.

## Complexity Tracking

Nenhuma violação da Constituição.
