---
description: "Task list for 054-src-egressos-curation (Issue #17)"
---

# Tasks: Curadoria para Extensões (SRC) e Egressos-Dados com Envio Apenas do Arquivo de Correções

**Input**: Design documents from `/specs/054-src-egressos-curation/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/project-curation-api.md`

**Tests**: Obrigatórios (TDD estrito pela Constituição do projeto).

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

- [X] T001 Confirmar suíte base passando (`cargo test --manifest-path src-tauri/Cargo.toml --lib` e `npm --prefix frontend test`)

---

## Phase 2: Foundational (Blocking Prerequisites)

- [X] T002 Criar migração SQLite `src-tauri/migrations/012_project_curation_operations.sql` definindo `project_curation_operations` e registrar em `MIGRATIONS` e `IDEMPOTENT_TABLE_MIGRATIONS` em `src-tauri/src/db.rs`
- [X] T003 Criar módulo base `src-tauri/src/project_curation.rs` (exportado em `src-tauri/src/lib.rs`) com `ProjectCurationOperation`, `ProjectCurationOperationsList`, `list_project_operations`, `undo_or_discard_project_operation` e `mark_operation_pending_removal`
- [X] T004 Atualizar `src-tauri/src/sync_domain.rs` com `DEFAULT_SRC_CURATION_PATH = "estado/curadoria.json"`, `DEFAULT_EGRESSOS_DADOS_CURATION_PATH = "data/curadoria.json"`, `DEFAULT_SRC_REPORT_URL = "https://ifesserra-lab.github.io/extensoes/api/curadoria_relatorio.json"`, `effective_project_config` e `validate_path`

**Checkpoint**: Persistência, structs compartilhadas e configurações de sincronização prontas.

---

## Phase 3: User Story 1 - Curadoria baseada em operações `set_field` para o projeto `src` (Priority: P1) 🎯 MVP

**Goal**: Gravar `set_field` para os 6 campos aceitos do SRC (`acao_id` + `processo`, sem `(inferida)` em `old_value`), validar contrato do `extensoes` antes de qualquer HTTP e enviar apenas `estado/curadoria.json`.

### Tests for User Story 1 ⚠️

- [X] T005 [US1] Adicionar testes unitários TDD em `src-tauri/src/project_curation.rs` cobrindo `apply_src_acao_edit_with_curation` (6 campos aceitos vs edição apenas local, remoção de `(inferida)` em `old_value`, consolidação/reversão), `validate_src_operation` (10 chaves exatas, 500 chars, `acao_id` só dígitos até 7, `processo`, valores existentes no SRC, `Coordenador(a)` nome+sobrenome válido, barreira LGPD) e `build_src_curations_json` (união sem duplicar `op_id`)
- [X] T006 [P] [US1] Adicionar testes wiremock TDD em `src-tauri/tests/sync_github.rs` para `upload_src_curation_with_options` (envia apenas `estado/curadoria.json`, promove `pending` válidas para `sent`, ignora `pending` inválidas sem bloquear, bloqueia 0-válidas offline e bloqueia segundo envio sem pendências)

### Implementation for User Story 1

- [X] T007 [US1] Implementar `apply_src_acao_edit_with_curation`, `validate_src_operation`, `partition_src_pending_for_upload` e `build_src_curations_json` em `src-tauri/src/project_curation.rs`
- [X] T008 [US1] Implementar `upload_src_curation_with_options` em `src-tauri/src/sync_github.rs` e integrar `src_update_acao` (`reason` opcional/condicional) e `github_upload` (`project == "src"`) em `src-tauri/src/commands.rs`
- [X] T009 [US1] Atualizar `frontend/src/components/SrcAcoesPage.jsx` e `frontend/tests/unit/SrcAcoesPage.curation.test.jsx` exibindo aviso discreto dos 6 campos sincronizáveis e exigindo "Motivo da correção" apenas quando algum deles muda

---

## Phase 4: User Story 2 - Curadoria baseada em operações `set_field` para `egressos_dados` (Priority: P1) 🎯 MVP

**Goal**: Gravar `set_field` identificado por `slug` para `cargo_atual`, `empresa_atual`, `local_atual`, validar regras do `egressos-dados` offline (1..160 chars, linha única, sem controle/invisíveis/PII/dinheiro/`<`/`>`/cor hex/nome completo do cadastro) e enviar apenas `data/curadoria.json` (incluindo `pending_removal` e lista vazia `[]`).

### Tests for User Story 2 ⚠️

- [X] T010 [US2] Adicionar testes unitários TDD em `src-tauri/src/project_curation.rs` cobrindo `apply_egressos_dados_edit_with_curation` (3 campos aceitos com `slug` vs outros locais), `validate_egressos_dados_operation` (`slug`, 1..160 chars, linha única, sem invisíveis/PII/dinheiro/`<`/`>`/`#A1B2C3`/nome completo do cadastro) e `build_egressos_dados_curations_json` (9 chaves, união com remoto, exclusão de `pending_removal`, lista vazia `[]`)
- [X] T011 [P] [US2] Adicionar testes wiremock TDD em `src-tauri/tests/sync_github.rs` para `upload_egressos_dados_curation_with_options` (envia apenas `data/curadoria.json`, barra inválidas offline, remove `pending_removal` gerando `operations: []` sem apagar arquivo)

### Implementation for User Story 2

- [X] T012 [US2] Implementar `extract_alumni_slug`, `apply_egressos_dados_edit_with_curation`, `validate_egressos_dados_operation`, `partition_egressos_dados_pending_for_upload` e `build_egressos_dados_curations_json` em `src-tauri/src/project_curation.rs`
- [X] T013 [US2] Implementar `upload_egressos_dados_curation_with_options` em `src-tauri/src/sync_github.rs` e integrar `egressos_dados_update_row` (`reason` opcional/condicional) e `github_upload` (`project == "egressos_dados"`) em `src-tauri/src/commands.rs`
- [X] T014 [US2] Atualizar `frontend/src/components/EgressosDadosTablesPage.jsx` e `frontend/tests/unit/EgressosTables.curation.test.jsx` exibindo aviso discreto dos 3 campos sincronizáveis e exigindo "Motivo da correção" apenas quando algum deles muda

---

## Phase 5: User Story 3 - Tornar o projeto `egressos` (site) somente leitura (Priority: P1)

**Goal**: Bloquear envio ao GitHub para `egressos` no núcleo Rust e na UI, mantendo download e visualização intactos com orientação para `egressos_dados`.

### Tests for User Story 3 ⚠️

- [X] T015 [US3] Adicionar teste TDD em `src-tauri/src/sync_domain.rs` verificando que `check_upload_allowed("egressos")` retorna erro orientando para `egressos_dados`
- [X] T016 [P] [US3] Adicionar teste Vitest TDD em `frontend/tests/unit/SyncPanel.test.jsx` verificando modo somente leitura para `project="egressos"` (sem botão de envio, com aviso direcionando para `egressos_dados`)

### Implementation for User Story 3

- [X] T017 [US3] Atualizar `check_upload_allowed` em `src-tauri/src/sync_domain.rs`, rejeitar `project == "egressos"` em `github_upload` (`src-tauri/src/commands.rs`), atualizar `frontend/src/pages/egressos/index.astro` (`allowUpload={false}`) e `frontend/src/components/SyncPanel.jsx` (aviso somente leitura para `egressos` + placeholders `estado/curadoria.json` e `data/curadoria.json`)

---

## Phase 6: User Story 4 - Reconciliação de relatórios e tela de Operações de Curadoria (Priority: P2)

**Goal**: Reconciliar `curadoria_relatorio.json` automaticamente no download e sob demanda na tela de Operações de Curadoria de `src` e `egressos_dados`, reaplicando operações abertas e permitindo Desfazer, Descartar e Remover no próximo envio.

### Tests for User Story 4 ⚠️

- [X] T018 [US4] Adicionar testes unitários TDD em `src-tauri/src/project_curation.rs` para `reconcile_src_report` (6 outcomes + reaplicação local) e `reconcile_egressos_dados_report` (5 outcomes + reaplicação local)
- [X] T019 [P] [US4] Adicionar testes Vitest TDD em `frontend/tests/unit/ProjectCurationOperationsPage.test.jsx` e `frontend/tests/unit/api.test.js` cobrindo filtros, `source_value`, `report_reason`, Desfazer (`pending`), Descartar (`invalid`), Remover no próximo envio (`egressos_dados`) e Atualizar relatório

### Implementation for User Story 4

- [X] T020 [US4] Implementar `reconcile_src_report`, `reapply_src_open_operations`, `reconcile_egressos_dados_report` e `reapply_egressos_dados_open_operations` em `src-tauri/src/project_curation.rs`, integrar no download de `src` / `egressos_dados` em `src-tauri/src/sync_github.rs` e expor comandos `/curation/...` em `src-tauri/src/commands.rs` e `src-tauri/src/lib.rs`
- [X] T021 [US4] Mapear rotas `/curation/operations`, `DELETE`, `mark-removal`, `refresh-report` e repasse de `_curation_reason` em `frontend/src/services/api.js`
- [X] T022 [US4] Criar `frontend/src/components/ProjectCurationOperationsPage.jsx`, páginas `frontend/src/pages/src/curadoria.astro` e `frontend/src/pages/egressos-dados/curadoria.astro`, e links de navegação nos dashboards de `src` e `egressos-dados`

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T023 Atualizar testes legados que esperavam envio de dados inteiros para `src`, `egressos_dados` ou `egressos` em `src-tauri/tests/sync_github.rs` e `frontend/tests/unit/SyncPanel.test.jsx`
- [X] T024 Executar verificação completa (`npm --prefix frontend test`, `npm --prefix frontend run build` e `cargo test --manifest-path src-tauri/Cargo.toml`) garantindo 0 falhas

---

## Dependencies & Execution Order

- `T001` → `T002`–`T004` → `US1` (`T005`–`T009`), `US2` (`T010`–`T014`), `US3` (`T015`–`T017`) → `US4` (`T018`–`T022`) → `T023`–`T024`.

## Implementation Strategy

1. Base (`T001`–`T004`): migração `012`, structs/CRUD base e defaults de sincronização.
2. `US1` (`src`), `US2` (`egressos_dados`) e `US3` (`egressos` somente leitura) em ciclo TDD estrito.
3. `US4` (reconciliação automática + sob demanda e UI de operações) e verificação completa (`T023`–`T024`).
