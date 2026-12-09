# Tasks: Fusão de Duplicatas como Operação `merge` por `horizon_id`

**Input**: Design documents from `specs/046-curation-merge-operation/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/curation-merge.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` → `US2` → `US3`).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `046-curation-merge-operation` (herdando `045-curation-operations-log` e tabela `hv2_curation_operations`)

---

## Phase 2: User Story 1 - Gravar operação `merge` com `horizon_id` ao fundir duplicatas na aba Horizon (Priority: P1) 🎯 MVP

**Goal**: Toda fusão válida de duplicatas na aba Horizon v2 (`person`, `organization`, `research_group`) exige motivo obrigatório (`reason`), continua aplicando a fusão na base local e grava a operação `merge` com `keep_horizon_id`, `merged_horizon_ids`, `entity_type`, `reason`, `author` da sessão, `created_at` UTC e `status = pending`.

**Independent Test**: Fundir A e B (`researchers`, `groups`, `organizations`) com motivo válido via `apply_merge_with_curation` e via `MergeModal`; confirmar fusão local aplicada e operação `merge` gravada com `keep_horizon_id = A` e `merged_horizon_ids = [B]` (e fusão tripla `[B, C]`).

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T002 [P] [US1] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo `apply_merge_with_curation`: fusão A+B e A+B+C em `researchers` (`entity_type = "person"`), `groups` (`research_group`) e `organizations` (`organization`) gravando `keep_horizon_id`, `merged_horizon_ids`, `reason`, `author`, `created_at` UTC e `status = "pending"`, além de aplicar a fusão na tabela local `hv2_*`
- [X] T003 [P] [US1] Escrever teste em `frontend/tests/unit/api.test.js` validando que `POST /horizon-v2/merge/:entity` encaminha `reason` para `hv2_merge_entities` preservando retrocompatibilidade quando omitido
- [X] T004 [P] [US1] Escrever testes em `frontend/tests/unit/MergeModal.test.jsx` validando que quando `requireReason` está ativo, o modal exibe o campo obrigatório **"Motivo da fusão"**, desabilita **Confirmar Fusão** sem motivo e repassa `reason` no callback `onMerge`

### Implementation for User Story 1

- [X] T005 [US1] Adicionar `keep_horizon_id` e `merged_horizon_ids` em `CurationOperation` e implementar `apply_merge_with_curation` em `src-tauri/src/curation_domain.rs` (usando `special::hv2_merge` + gravação em `hv2_curation_operations`)
- [X] T006 [US1] Atualizar comando Tauri `hv2_merge_entities` em `src-tauri/src/commands.rs` para receber `reason: Option<String>`, obter `author` de `state.require_session()?.username` e delegar a `curation_domain::apply_merge_with_curation`
- [X] T007 [US1] Atualizar rota `POST /horizon-v2/merge/:entity` em `frontend/src/services/api.js` para repassar `reason` quando presente
- [X] T008 [US1] Adicionar prop `requireReason = false` com campo obrigatório **"Motivo da fusão"** em `frontend/src/components/MergeModal.jsx`, repassar `requireMergeReason={apiPrefix === '/horizon-v2'}` por `frontend/src/components/EntityTable.jsx` e `frontend/src/components/EntityPage.jsx` e enviar `reason` no `handleMerge`

**Checkpoint**: User Story 1 (MVP) completa e verificável de forma independente.

---

## Phase 3: User Story 2 - Proteger arquivos de identidade/aliases e validar integridade da fusão (Priority: P2)

**Goal**: Rejeitar antes de alterar a base local qualquer fusão com entidade não permitida (fora de `person`/`organization`/`research_group`), motivo vazio, registro mantido ou absorvido sem `horizon_id`, ou `keep_horizon_id` contido em `merged_horizon_ids`, e garantir que `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json` nunca sejam alterados.

**Independent Test**: Tentar fundir em entidade não permitida (`campuses`/`articles`), sem motivo ou com registro sem `horizon_id` confirmando rejeição antes de tocar no banco; após fusão válida, confirmar que `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json` saem byte a byte intactos em `build_horizon_v2_archive`.

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T009 [P] [US2] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo rejeições pré-fusão (entidade fora de `person`/`organization`/`research_group`, `reason` vazio, `keep` sem `horizon_id`, duplicado sem `horizon_id`, `keep_horizon_id` igual ao duplicado) sem alterar os registros locais, e teste garantindo preservação byte a byte de `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json` após fusão local

### Implementation for User Story 2

- [X] T010 [US2] Garantir que todas as validações pré-fusão (`MERGEABLE_ENTITY_TYPES`, `reason`, `horizon_id` de todos os participantes e unicidade de `keep_horizon_id` vs `merged_horizon_ids`) executam antes de `special::hv2_merge` em `src-tauri/src/curation_domain.rs`

**Checkpoint**: User Stories 1 e 2 verificadas e protegidas contra estados inválidos.

---

## Phase 4: User Story 3 - Visualizar e cancelar operações `merge` na tela de Operações de Curadoria (Priority: P2)

**Goal**: Exibir operações `merge` (`keep_horizon_id` e lista `merged_horizon_ids`) junto com `set_field` na tela `/horizon/curadoria` com filtros/contadores por status, e permitir cancelar operações `merge` com status `pending` (exibindo aviso claro de que os registros locais absorvidos só reaparecerão ao reimportar o ZIP).

**Independent Test**: Listar operações `merge` + `set_field`, filtrar por status, cancelar um `merge` `pending` via `undo_pending_operation` e via `CurationOperationsPage` (confirmando o aviso de reimportação e bloqueio para `merge` `sent`).

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T011 [P] [US3] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo listagem de operações `merge` (com `keep_horizon_id` e `merged_horizon_ids` populados) e `undo_pending_operation` cancelando `merge` `pending` (e rejeitando `merge` `sent`/`applied`)
- [X] T012 [P] [US3] Escrever teste em `frontend/tests/unit/CurationOperationsPage.test.jsx` cobrindo exibição de operação `merge` (badge `merge`, `keep_horizon_id`, lista `merged_horizon_ids`), aviso de reimportação na confirmação ao cancelar `merge` `pending`, e ausência do botão para `merge` já enviada

### Implementation for User Story 3

- [X] T013 [US3] Atualizar `list_operations` (desserializando `merged_horizon_ids_json` e preenchendo `keep_horizon_id`) e `undo_pending_operation` (permitindo remover `op == "merge"` quando `status == "pending"`) em `src-tauri/src/curation_domain.rs`
- [X] T014 [US3] Atualizar `frontend/src/components/CurationOperationsPage.jsx` para exibir claramente operações `merge` (`Mantido` + `Absorvidos`) e mensagem de confirmação específica avisando que os registros locais absorvidos só reaparecerão ao reimportar o ZIP

**Checkpoint**: Todas as 3 User Stories (`US1`, `US2`, `US3`) completas e testadas.

---

## Phase 5: Polish & Cross-Cutting Concerns

- [X] T015 Executar build de produção do front-end (`npm --prefix frontend run build`) e confirmar 0 erros no `astro check`
- [X] T016 Executar suíte completa de testes front-end (`npm --prefix frontend test -- --run`) e Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) confirmando 100% de aprovação sem regressões
- [X] T017 Validar todos os cenários do `specs/046-curation-merge-operation/quickstart.md`
