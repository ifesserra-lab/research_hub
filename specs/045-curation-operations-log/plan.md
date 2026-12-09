# Implementation Plan: Registro de Correções como Operações de Curadoria (`set_field`)

**Branch**: `045-curation-operations-log` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/045-curation-operations-log/spec.md` (Issue #5 — Curadoria como fonte de verdade 2/5)

## Summary

Implementar o registro estruturado de operações de curadoria (`set_field`) para toda edição na aba Horizon v2: adicionar a migração SQLite `011_horizon_curation_operations.sql` (tabela `hv2_curation_operations` preservada entre reimportações), criar o módulo Rust puro `src-tauri/src/curation_domain.rs` responsável por validar motivo obrigatório (`reason`), resolver campos relacionais (`campus`, `research_group`, `organization`) para o `horizon_id` do registro apontado, consolidar edições `pending` preservando o `old_value` original do ZIP, listar com filtro por status e desfazer operações `pending` atomicamente; expor comandos IPC em `commands.rs`/`api.js`; adicionar seletor relacional e campo obrigatório de motivo em `EntityForm.jsx`; e criar a tela dedicada **Operações de Curadoria** (`/horizon/curadoria`) no menu lateral da aba Horizon.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `rusqlite = "0.32"` (`bundled`), `serde_json = "1.0"`, `tauri = "2.11.3"`, React/Astro/Vitest — **nenhuma nova dependência externa**  
**Storage**: SQLite embarcado (`hub.db`) com migração `011_horizon_curation_operations.sql` (`PRAGMA user_version = 11`)  
**Testing**: `cargo test` (testes unitários e de integração em SQLite em memória) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Escrita transacional atômica (<10 ms em SQLite local) e listagem indexada por status e data  
**Constraints**: 100% offline e autocontido; zero alteração nas abas Horizon legado, SRC, Egressos e Egressos — Dados; `hv2_curation_operations` nunca apagada em reimportações de ZIP; `author` obtido exclusivamente da sessão autenticada em Rust  
**Scale/Scope**: 1 migração SQL, 1 novo módulo Rust (`curation_domain.rs`), integração em `db.rs`/`commands.rs`/`lib.rs`/`api.js`, atualização de `EntityForm.jsx`/`EntityPage.jsx`/`HorizonDashboard.astro`, e 1 nova página (`CurationOperationsPage.jsx` + `curadoria.astro`)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes escritos primeiro (red → green → refactor) para migração, `curation_domain.rs`, `api.js`, `EntityForm.jsx` e `CurationOperationsPage.jsx`. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Horizon legado e demais abas permanecem intocados; reimportação do Horizon v2 preserva histórico de operações. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Cobertura automatizada em `cargo test` (SQLite em memória) e `Vitest`, multiplataforma Linux + Windows. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Edições diretas do Admin continuam imediatas na base local, agora auditadas com motivo e reversíveis enquanto `pending`. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | SQLite embarcado único, UUID v4 e UTC ISO 8601 gerados localmente sem rede ou dependências externas. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Validação de `reason`, resolução relacional por `horizon_id`, consolidação `pending`, `author` da sessão, transação atômica e `undo` residem 100% em `src-tauri/src/curation_domain.rs`; toda comunicação IPC passa por `frontend/src/services/api.js`. |

Nenhuma violação de constituição identificada.

## Project Structure

### Documentation (this feature)

```text
specs/045-curation-operations-log/
├── plan.md                              # Este documento
├── research.md                          # Decisões técnicas (isolamento, consolidação, relacionais, UUID/UTC)
├── data-model.md                        # Schema 011, mapa relacional e transições de estado
├── quickstart.md                        # Guia executável de validação
├── contracts/
│   └── curation-operations.md           # Contratos IPC e UI
└── tasks.md                             # A ser gerado por /speckit-tasks
```

### Source Code (repository root)

```text
src-tauri/
├── migrations/
│   └── 011_horizon_curation_operations.sql  # [NOVO] Tabela hv2_curation_operations + índices
└── src/
    ├── lib.rs                               # Registrar `pub mod curation_domain;` e novos comandos Tauri
    ├── db.rs                                # Registrar migração 011 e testes
    ├── curation_domain.rs                   # [NOVO] Lógica pura de set_field, relacionais, consolidação, listagem e undo
    └── commands.rs                          # Atualizar `hv2_update_entity` (reason + author da sessão) e expor comandos de curadoria

frontend/
└── src/
    ├── services/
    │   └── api.js                           # Rotas /horizon-v2/curation/* e extração de _curation_reason em PUT /horizon-v2/:entity/:id
    ├── layouts/
    │   └── HorizonDashboard.astro           # Link "Operações de Curadoria" (/horizon/curadoria) no menu lateral
    ├── pages/horizon/
    │   └── curadoria.astro                  # [NOVO] Página Astro montando CurationOperationsPage
    └── components/
        ├── EntityForm.jsx                   # Campo obrigatório "Motivo da correção" + seletores dropdown relacionais no Horizon v2
        ├── EntityPage.jsx                   # Encaminhar reason no handleSave do Horizon v2
        └── CurationOperationsPage.jsx       # [NOVO] Listagem com filtro por status, contadores e botão Desfazer para pending
```

**Structure Decision**: Toda a regra de negócio de curadoria (validação, consolidação `pending`, resolução de `horizon_id` relacional e `undo` transacional) fica concentrada em `src-tauri/src/curation_domain.rs`, preparando diretamente a extensão para `merge` (Issue #6), exportação `horizon_curations.json` (Issue #7) e importação de `curation_report.json` (Issue #8).

## Complexity Tracking

Nenhuma violação da constituição a justificar.
