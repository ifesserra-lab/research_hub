# Tasks: Registro de Correções como Operações de Curadoria (`set_field`)

**Input**: Design documents from `specs/045-curation-operations-log/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/curation-operations.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` → `US2` → `US3`) para entregas independentes e incrementais.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos, sem dependência de task incompleta)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `045-curation-operations-log` (herdando `044-horizon-id-identity` com testes passando)

---

## Phase 2: Foundational (Migração `011` e Infraestrutura Base de Curadoria)

**Purpose**: Criar a tabela isolada `hv2_curation_operations` com índices e garantir sobrevivência a reimportações de ZIP.

**⚠️ CRITICAL**: Bloqueia US1, US2 e US3.

### Tests (TDD — Red First) ⚠️

- [X] T002 [P] Escrever testes em `src-tauri/src/db.rs` validando migração `011_horizon_curation_operations.sql` (tabela `hv2_curation_operations`, colunas, constraints `CHECK` em `op` e `status`, índices e upgrade sem perda de dados a partir da versão 10)
- [X] T003 [P] Escrever teste em `src-tauri/src/import.rs` garantindo que `import_horizon_v2_archive` preserva integralmente as operações gravadas em `hv2_curation_operations`

### Implementation (Green)

- [X] T004 Criar migração `src-tauri/migrations/011_horizon_curation_operations.sql` com tabela `hv2_curation_operations` e índices `idx_hv2_curation_ops_status`, `idx_hv2_curation_ops_entity_hid` e `idx_hv2_curation_ops_created_at`
- [X] T005 Registrar `011_horizon_curation_operations.sql` em `MIGRATIONS` (`PRAGMA user_version = 11`) em `src-tauri/src/db.rs`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib db::` e teste de preservação em `import.rs` passando.

---

## Phase 3: User Story 1 - Registrar cada edição de campo como operação `set_field` com motivo obrigatório (Priority: P1) 🎯 MVP

**Goal**: Toda edição de campo escalar na aba Horizon v2 exige `reason` obrigatório, grava atomicamente a alteração local e a operação `set_field` (`op_id` UUID v4, `entity_type` canônico, `horizon_id`, `field`, `old_value`, `new_value`, `reason`, `author` da sessão, `created_at` UTC ISO 8601, `status = pending`), consolidando re-edições pendentes no mesmo campo.

**Independent Test**: Editar campos em `hv2_researchers`/`hv2_initiatives` com `reason` via `apply_set_field_edit` e via `EntityForm`; confirmar bloqueio sem `reason`, bloqueio sem `horizon_id`, consolidação `pending` preservando `old_value` original e ausência de operação quando nada mudou.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T006 [P] [US1] Escrever testes unitários em `src-tauri/src/curation_domain.rs` cobrindo `apply_set_field_edit`: gravação de `set_field` (UUID v4, `entity_type = "person"`, `old_value`, `new_value`, `reason`, `author`, `created_at` UTC ISO 8601 com `Z`, `status = "pending"`), múltiplos campos numa edição, bloqueio sem `reason`, bloqueio quando registro não tem `horizon_id`, no-op quando nada mudou, e consolidação de segunda edição `pending` preservando `old_value` (e removendo se voltar ao valor original)
- [X] T007 [P] [US1] Escrever testes em `frontend/tests/unit/api.test.js` validando extração de `_curation_reason` em `PUT /horizon-v2/:entity/:id` (enviado como `reason` para `hv2_update_entity`) e rotas `/horizon-v2/curation/*`
- [X] T008 [P] [US1] Escrever testes em `frontend/tests/unit/EntityForm.test.jsx` validando campo obrigatório **"Motivo da correção"** no Horizon v2 (bloqueio ao salvar sem motivo, envio de `_curation_reason` quando preenchido, e ausência do campo no Horizon legado ou em modo criação)

### Implementation for User Story 1

- [X] T009 [US1] Criar módulo `src-tauri/src/curation_domain.rs` com geração de UUID v4, timestamp UTC ISO 8601, tipos `CurationOperation` / `CurationStatusCounts` / `CurationOperationsList` e implementação transacional de `apply_set_field_edit`, e registrar `pub mod curation_domain;` em `src-tauri/src/lib.rs`
- [X] T010 [US1] Atualizar comando `hv2_update_entity` em `src-tauri/src/commands.rs` para receber `reason: Option<String>`, extrair `author` de `state.require_session()?.username` e delegar a `curation_domain::apply_set_field_edit`
- [X] T011 [US1] Atualizar `PUT /horizon-v2/:entity/:id` em `frontend/src/services/api.js` para extrair `_curation_reason` do corpo e repassá-lo como `reason` ao comando `hv2_update_entity`
- [X] T012 [US1] Adicionar campo obrigatório **"Motivo da correção"** com validação no `submit` em `frontend/src/components/EntityForm.jsx` quando `showHorizonId && isEditing`, enviando `_curation_reason` no payload de `onSubmit`

**Checkpoint**: User Story 1 (MVP) completa e testada independentemente.

---

## Phase 4: User Story 2 - Resolver campos relacionais para o `horizon_id` do registro apontado (Priority: P2)

**Goal**: Campos relacionais (`campus`, `research_group`, `organization`) na aba Horizon v2 oferecem seletor dropdown carregado da base local (nome + `horizon_id`), gravam o `horizon_id` do registro apontado em `new_value` (e o anterior em `old_value`), atualizam a representação local na linha `hv2_*` e bloqueiam destino sem `horizon_id`.

**Independent Test**: Editar o campo `campus` de um pesquisador de `campus:serra` para `campus:vitoria` via `apply_set_field_edit` e pelo seletor do `EntityForm`; confirmar `old_value = "campus:serra"`, `new_value = "campus:vitoria"`, atualização do JSON local do pesquisador e erro de validação quando o destino não tem `horizon_id`.

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T013 [P] [US2] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo campos relacionais (`campus`, `research_group`, `organization`): extração de `old_value` a partir do JSON local, gravação do `horizon_id` do destino em `new_value`, atualização do JSON local preservando formato (objeto vs array), `list_relational_options` ordenado por nome, e rejeição quando o registro de destino não possui `horizon_id`
- [X] T014 [P] [US2] Escrever teste em `frontend/tests/unit/EntityForm.test.jsx` validando carregamento e seleção do dropdown relacional (`campus`, `research_group`, `organization`) com `Nome (horizon_id)` no Horizon v2 e envio do `horizon_id` selecionado no `onSubmit`

### Implementation for User Story 2

- [X] T015 [US2] Implementar resolução de campos relacionais (`campus`, `research_group`, `organization`) e `list_relational_options` em `src-tauri/src/curation_domain.rs`
- [X] T016 [US2] Expor comando Tauri `hv2_relational_options` em `src-tauri/src/commands.rs`, registrá-lo em `src-tauri/src/lib.rs` e adicionar rota `GET /horizon-v2/curation/relational-options` em `frontend/src/services/api.js`
- [X] T017 [US2] Renderizar seletor `<select>` relacional nos campos `campus`, `research_group` e `organization` em `frontend/src/components/EntityForm.jsx` quando `showHorizonId && isEditing`, populado via `/horizon-v2/curation/relational-options?target=...`

**Checkpoint**: User Stories 1 e 2 funcionando de forma independente.

---

## Phase 5: User Story 3 - Consultar histórico de operações com filtro por status e desfazer operações `pending` (Priority: P2)

**Goal**: Oferecer a tela dedicada **Operações de Curadoria** (`/horizon/curadoria`) no menu lateral da aba Horizon listando operações com filtro por status (`Todos`, `pending`, `sent`, `applied`, `conflict`) e contadores, permitindo desfazer operações `pending` atomicamente (restaurando o campo local ao valor original).

**Independent Test**: Criar operações com status variados, listar/filtrar por status via `list_operations` e `CurationOperationsPage`, acionar **Desfazer** numa operação `pending` confirmando remoção da operação e restauração do campo local (inclusive campo relacional), e confirmar que operações `sent`/`applied`/`conflict` não podem ser desfeitas.

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T018 [P] [US3] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo `list_operations` (ordenação, filtro por status e `counts`) e `undo_pending_operation` (remoção atômica + restauração de `old_raw_value` em campo escalar e campo relacional; rejeição com erro `Validation` para `sent`/`applied`/`conflict` e `NotFound` para `op_id` inexistente)
- [X] T019 [P] [US3] Criar suíte de testes unitários em `frontend/tests/unit/CurationOperationsPage.test.jsx` cobrindo renderização da lista, filtro por status com contadores, exibição do botão **Desfazer** apenas para `pending`, confirmação e chamada `DELETE /horizon-v2/curation/operations/:opId`

### Implementation for User Story 3

- [X] T020 [US3] Implementar `list_operations` e `undo_pending_operation` em `src-tauri/src/curation_domain.rs`
- [X] T021 [US3] Expor comandos Tauri `hv2_list_curation_operations` e `hv2_undo_curation_operation` em `src-tauri/src/commands.rs`, registrá-los em `src-tauri/src/lib.rs` e adicionar rotas `GET /horizon-v2/curation/operations` e `DELETE /horizon-v2/curation/operations/:opId` em `frontend/src/services/api.js`
- [X] T022 [P] [US3] Criar componente `frontend/src/components/CurationOperationsPage.jsx` com filtros por status + contadores, tabela completa das operações, badges de status e botão **Desfazer** (com confirmação) apenas para `pending`
- [X] T023 [US3] Criar página `frontend/src/pages/horizon/curadoria.astro` e adicionar link **"Operações de Curadoria"** no menu lateral de `frontend/src/layouts/HorizonDashboard.astro`

**Checkpoint**: Todas as 3 User Stories (`US1`, `US2`, `US3`) completas e testadas independentemente.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T024 Executar build de produção do front-end (`npm --prefix frontend run build`) e confirmar 0 erros no `astro check`
- [X] T025 Executar suíte completa de testes front-end (`npm --prefix frontend test -- --run`) e Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) confirmando 100% de aprovação sem regressões nas demais abas
- [X] T026 Validar todos os cenários do `specs/045-curation-operations-log/quickstart.md`

---

## Dependencies & Execution Order

- **Phase 1 → Phase 2**: Migração `011` desbloqueia todas as User Stories.
- **Phase 3 (US1 — MVP)**: Depende de Phase 2.
- **Phase 4 (US2)** e **Phase 5 (US3)**: Dependem de Phase 3 (`curation_domain.rs` e `EntityForm.jsx` base).
- **Phase 6 (Polish)**: Depende de US1, US2 e US3 concluídas.

## Implementation Strategy

1. **MVP First (Phases 1–3)**: Edição na aba Horizon já registra operações `set_field` auditáveis com `reason` obrigatório e consolidação `pending`.
2. **Incremental Delivery**: Adicionar seletores relacionais por `horizon_id` (Phase 4) e a tela dedicada de Operações de Curadoria com filtro e Desfazer (Phase 5).
3. **Final Verification (Phase 6)**: `astro check && astro build`, `Vitest` e `cargo test`.
