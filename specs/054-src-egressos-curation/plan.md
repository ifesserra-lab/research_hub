# Implementation Plan: Curadoria para Extensões (SRC) e Egressos-Dados com Envio Apenas do Arquivo de Correções

**Branch**: `054-src-egressos-curation` | **Date**: 2026-12-15 | **Spec**: [spec.md](file:///home/thiagodeps/researchhub_leds/research_hub/specs/054-src-egressos-curation/spec.md)

**Input**: Feature specification from `/specs/054-src-egressos-curation/spec.md`

## Summary

Replicar o fluxo de curadoria auditável e não bloqueante do Horizon v2 para os projetos `src` (Extensões) e `egressos_dados` (Issue #17), substituindo o envio dos dados inteiros pelo envio exclusivo de `estado/curadoria.json` (`src`) e `data/curadoria.json` (`egressos_dados`) via nova branch/PR, tornando `egressos` (site) somente leitura e integrando a reconciliação de `curadoria_relatorio.json` + tela de Operações de Curadoria para ambos os projetos.

## Technical Context

**Language/Version**: Rust (edition 2021) + JavaScript/React (Astro + React 18)  
**Primary Dependencies**: Tauri 2.0, `rusqlite` (bundled), `serde` / `serde_json`, `reqwest`, Tailwind CSS  
**Storage**: SQLite em arquivo único (`src-tauri/migrations/012_project_curation_operations.sql`)  
**Testing**: `cargo test` (unitário/integração SQLite + wiremock) e `npm --prefix frontend test` (Vitest + Testing Library)  
**Target Platform**: Desktop Linux, Windows e macOS (Tauri 2.0)  
**Project Type**: desktop-app  
**Performance Goals**: Validação pré-envio em memória antes de qualquer chamada de rede ao GitHub  
**Constraints**: Toda regra de negócio, SQL e validação em `src-tauri/src/`; fronteira IPC única em `frontend/src/services/api.js`; TDD obrigatório  
**Scale/Scope**: Migração `012`, novo módulo `project_curation.rs`, integração em `db.rs`, `src_domain.rs`, `egressos_dados_domain.rs`, `sync_domain.rs`, `sync_github.rs`, `commands.rs`, `api.js`, páginas/componentes React e testes.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. TDD Obrigatório**: PASS — testes Rust (`project_curation`, `sync_github`, `db`) e Vitest serão escritos antes das implementações.
- **II. Paridade Funcional Antes de Melhoria**: PASS — alteração explícita de escopo definida na Issue #17 com contratos fechados nos repositórios de destino.
- **III. Testes Rigorosos**: PASS — cobertura completa em `cargo test` (incluindo SQLite em memória e wiremock) e `Vitest`.
- **IV. CRUD Completo e Operações Diretas**: PASS — edição direta nos formulários com gravação automática de operações aceitas e edição local para demais campos.
- **V. Aplicação Desktop Local e Autocontida**: PASS — SQLite em arquivo único com migração `012` idempotente.
- **VI. Lógica de Negócio em Rust**: PASS — 100% da validação dos contratos `extensoes` e `egressos-dados`, reconciliação e persistência residem em `src-tauri/src/project_curation.rs` e `sync_github.rs`; fronteira IPC centralizada em `frontend/src/services/api.js`.

## Project Structure

### Documentation (this feature)

```text
specs/054-src-egressos-curation/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── project-curation-api.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/
├── migrations/012_project_curation_operations.sql
├── src/
│   ├── db.rs
│   ├── lib.rs
│   ├── project_curation.rs
│   ├── src_domain.rs
│   ├── egressos_dados_domain.rs
│   ├── sync_domain.rs
│   ├── sync_github.rs
│   └── commands.rs
└── tests/sync_github.rs

frontend/
├── src/
│   ├── services/api.js
│   ├── components/
│   │   ├── ProjectCurationOperationsPage.jsx
│   │   ├── SrcAcoesPage.jsx
│   │   ├── EgressosDadosTablesPage.jsx
│   │   └── SyncPanel.jsx
│   └── pages/
│       ├── egressos/index.astro
│       ├── src/curadoria.astro
│       └── egressos-dados/curadoria.astro
└── tests/unit/
    ├── ProjectCurationOperationsPage.test.jsx
    ├── SrcAcoesPage.curation.test.jsx
    ├── EgressosTables.curation.test.jsx
    ├── SyncPanel.test.jsx
    └── api.test.js
```

**Structure Decision**: Extensão limpa da arquitetura Tauri 2.0 mantendo `hv2_curation_operations` isolada do Horizon v2 e concentrando `src` + `egressos_dados` em `project_curation.rs` e `ProjectCurationOperationsPage.jsx`.

## Complexity Tracking

Nenhuma violação da Constituição.
