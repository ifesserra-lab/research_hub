# Implementation Plan: Identidade Estável por `horizon_id` nos Registros do Horizon

**Branch**: `044-horizon-id-identity` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/044-horizon-id-identity/spec.md` (Issue #4 — Curadoria como fonte de verdade 1/5)

## Summary

Adicionar suporte à identidade estável `horizon_id` nas 15 tabelas isoladas da aba Horizon v2 (`hv2_*`): criar migração SQLite (`010_horizon_v2_horizon_id.sql`) com coluna `horizon_id TEXT` e índices nas 15 tabelas, registrar o mapeamento explícito `(tabela hv2_* → entity_type)` em `registry.rs`, ler `horizon_ids_canonical.json` durante `import_horizon_v2_archive` gravando o `horizon_id` de cada linha pelo par `(entity_type, id)` e produzindo um relatório estruturado de registros sem `horizon_id` (com totais exatos por entidade e amostra de até 100 itens), estender busca e resolução direta por `horizon_id` em `crud.rs`/`commands.rs` (mantendo `horizon_id` somente leitura e sem vazamento na exportação canônica), e exibir o `horizon_id` na tela de detalhe (`EntityForm.jsx`) e o relatório de ausências pós-importação (`DataControlCenter.jsx` / `SyncPanel.jsx`).

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `rusqlite = "0.32"` (`bundled`), `serde_json = "1.0"`, `zip = "2"`, `tauri = "2.11.3"`, React/Vitest — **nenhuma nova dependência externa**  
**Storage**: SQLite embarcado em arquivo único (`hub.db`) com migração sequencial `010_horizon_v2_horizon_id.sql` (`PRAGMA user_version = 10`)  
**Testing**: `cargo test` (unitários e integração em SQLite em memória) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Associação de `horizon_id` em `O(1)` por linha via `HashMap<(String, i64), String>` durante a importação; busca indexada em `hv2_*.horizon_id`; resposta da UI imediata com amostra limitada a 100 itens no relatório de ausências  
**Constraints**: Aplicação 100% local e offline; migração automática sem perda de dados em bancos existentes; zero regressão no Horizon legado e nos demais programas (`src`, `egressos`, `egressos_dados`); `horizon_id` somente leitura e não vazado em `*_canonical.json`  
**Scale/Scope**: 15 tabelas `hv2_*` (~78k entradas em `horizon_ids_canonical.json`); 1 migração SQL, 5 arquivos Rust (`db.rs`, `registry.rs`, `import.rs`, `crud.rs`, `export.rs`, `commands.rs`), `api.js` e 3 componentes React (`EntityForm.jsx`, `DataControlCenter.jsx`, `SyncPanel.jsx`)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Cada camada (migração, parser/importação, CRUD/busca/resolução por `horizon_id`, exportação e UI) seguirá estritamente red → green → refactor. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Horizon legado permanece intocado; `build_horizon_v2_archive` preserva colunas originais sem vazar `horizon_id`. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Cobertura automatizada via `cargo test` (SQLite em memória) e `Vitest`, multiplataforma (Linux e Windows). |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | CRUD existente preservado com `horizon_id` somente leitura visível no detalhe e pesquisável na listagem. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | SQLite embarcado único, funcionamento 100% offline, sem servidor ou processo externo. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Leitura de `horizon_ids_canonical.json`, associação, relatório de ausências, busca SQL, imutabilidade de `horizon_id` e lookup por identidade residem integralmente em `src-tauri/src/`. `frontend/src/services/api.js` permanece único ponto de acoplamento. |

Nenhuma violação de constituição identificada.

## Project Structure

### Documentation (this feature)

```text
specs/044-horizon-id-identity/
├── plan.md                              # Este documento
├── research.md                          # Estrutura de horizon_ids_canonical.json e decisões técnicas
├── data-model.md                        # Migração 010, mapeamento das 15 tabelas e HorizonIdImportReport
├── quickstart.md                        # Guia executável de validação
├── contracts/
│   └── horizon-id-identity.md           # Contratos IPC, busca, detalhe e relatório de importação
└── tasks.md                             # A ser gerado por /speckit-tasks
```

### Source Code (repository root)

```text
src-tauri/
├── migrations/
│   └── 010_horizon_v2_horizon_id.sql    # [NOVO] ALTER TABLE + CREATE INDEX nas 15 tabelas hv2_*
└── src/
    ├── db.rs                            # Registrar migração 010 e testes de migração
    ├── registry.rs                      # Coluna horizon_id + mapeamento horizon_entity_type() nas 15 HORIZON_V2_ENTITIES
    ├── import.rs                        # Leitor de horizon_ids_canonical.json, preenchimento de horizon_id e HorizonIdImportReport
    ├── crud.rs                          # Busca por horizon_id, imutabilidade em hv2_update, hv2_get_by_horizon_id e hv2_resolve_by_horizon_id
    ├── export.rs                        # Garantir que horizon_id não vaze no caminho degradado sem original.zip
    └── commands.rs                      # Expor comando hv2_get_by_horizon_id

frontend/
└── src/
    ├── services/
    │   └── api.js                       # Rota GET /horizon-v2/:route/by-horizon-id (único acoplamento IPC)
    └── components/
        ├── EntityForm.jsx               # Exibir bloco somente leitura de horizon_id com botão Copiar (no detalhe Horizon v2)
        ├── EntityPage.jsx               # Passar flag showHorizonId={apiPrefix === '/horizon-v2'} para EntityForm
        ├── DataControlCenter.jsx        # Exibir relatório horizon_id_report após importação local
        └── SyncPanel.jsx                # Exibir relatório horizon_id_report após download/importação do GitHub
```

**Structure Decision**: Centraliza todo o mapeamento de metadados em `registry.rs`, toda a lógica de importação, diagnóstico e consulta por identidade em `src-tauri/src/`, e restringe o front-end à renderização do `horizon_id` na tela de detalhe e do relatório de ausências pós-importação.

## Complexity Tracking

Nenhuma violação da constituição a justificar.
