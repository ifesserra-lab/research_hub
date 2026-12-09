# Tasks: Leitura de `curation_report.json` e Reaplicação Local de Operações Pendentes/Enviadas

**Input**: Design documents from `specs/048-curation-report-reapply/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/curation-report-reapply.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` + `US2` → `US3` → UI/Polish).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `048-curation-report-reapply` (herdando `047-curation-github-upload`)

---

## Phase 2: User Stories 1 & 2 — Reconciliação de `curation_report.json` e Resolução de Aliases (`resolved_horizon_id`) (Priority: P1/P2) 🎯 MVP

**Goal**: Ler `curation_report.json` da raiz do `exports_canonical.zip`, atualizar o status das operações locais `sent` por `op_id` para todos os 6 outcomes (`applied`, `already_matched`, `conflict` com `source_value`, `invalid` com `reason`, `missing_record`, `superseded`), atualizar `horizon_id` quando `resolved_horizon_id` for informado e propagar o alias para operações `pending`/`sent` com o mesmo `horizon_id` antigo.

**Independent Test**: Executar testes unitários em `curation_domain.rs` cobrindo os 6 outcomes, `source_value`, `reason`, propagação de `resolved_horizon_id`, `op_id` desconhecido e relatório ausente/vazio.

### Tests for User Stories 1 & 2 (TDD — Red First) ⚠️

- [X] T002 [P] [US1] Escrever testes em `src-tauri/src/curation_domain.rs` validando `reconcile_curation_report` para todos os 6 outcomes (`applied`, `already_matched`, `conflict` gravando `report_source_value`, `invalid` gravando `report_reason`, `missing_record`, `superseded`), tolerância a relatório ausente/vazio/`op_id` desconhecido e contadores expandidos em `CurationStatusCounts`
- [X] T003 [P] [US2] Escrever testes em `src-tauri/src/curation_domain.rs` validando que `resolved_horizon_id` atualiza o `horizon_id` da operação casada por `op_id` e propaga o mesmo alias para outras operações locais `pending`/`sent` (incluindo `merged_horizon_ids_json`)

### Implementation for User Stories 1 & 2

- [X] T004 [US1] Expandir `CurationStatusCounts` (`already_matched`, `invalid`, `missing_record`, `superseded`) e criar `CurationImportSummary` em `src-tauri/src/curation_domain.rs`
- [X] T005 [US1] Implementar `reconcile_curation_report` (suportando chaves `results`, `operations` ou array raiz) com atualização de status, `report_outcome`, `report_source_value`, `report_reason` e propagação de `resolved_horizon_id` (`US2`) em `src-tauri/src/curation_domain.rs`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib curation_domain::` passando com 100% de cobertura de `US1` e `US2`.

---

## Phase 3: User Story 3 — Reaplicação Local de Operações `pending`, `sent` e `conflict` na Importação do ZIP (Priority: P1)

**Goal**: Ao final de `import_horizon_v2_archive`, reaplicar automaticamente em ordem cronológica (`created_at ASC, op_id ASC`) todas as operações `pending`, `sent` e `conflict` (`set_field` escalar/relacional e `merge`) na base local, ignorando com segurança `horizon_id` inexistentes no novo ZIP e expondo `curation_report` no `ImportSummary` (mantendo Horizon legado intocado).

**Independent Test**: Importar um `exports_canonical.zip` via `import_horizon_v2_archive` contendo `curation_report.json` + tabelas cruas com operações locais `pending`, `sent` e `conflict` (`set_field` escalar, `set_field` relacional `campus` e `merge`) e confirmar que os registros locais refletem as correções e o `ImportSummary.curation_report` traz as contagens exatas.

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T006 [P] [US3] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo `reapply_open_operations` (`set_field` escalar, `set_field` relacional `campus`, `merge` local para `pending`/`sent`/`conflict`, exclusão de `applied`/`invalid`, e `reapply_skipped` quando `horizon_id` não existe)
- [X] T007 [P] [US3] Escrever testes de integração em `src-tauri/src/import.rs` importando um `exports_canonical.zip` com `curation_report.json` em `import_horizon_v2_archive` e verificando reconciliação + propagação de alias + reaplicação local + ausência de `curation_report` no Horizon legado (`import_archive`)

### Implementation for User Story 3

- [X] T008 [US3] Implementar `reapply_open_operations` e `reconcile_and_reapply_after_import` em `src-tauri/src/curation_domain.rs`
- [X] T009 [US3] Adicionar `curation_report: Option<CurationImportSummary>` em `ImportSummary`, extrair `curation_report.json` da raiz do ZIP e chamar `reconcile_and_reapply_after_import` ao final de `import_horizon_v2_archive` em `src-tauri/src/import.rs`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib curation_domain::` e `import::` passando 100%.

---

## Phase 4: Interface de Revisão e Resumo na Importação (`US1` & `US3` UI)

**Goal**: Exibir todos os status do relatório (`applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`), `report_source_value` em conflitos e `report_reason` em operações inválidas em `/horizon/curadoria`, além de exibir resumo conciso de reconciliação na importação da aba Horizon (`DataControlCenter.jsx` e `SyncPanel.jsx`).

### Tests for UI (TDD — Red First) ⚠️

- [X] T010 [P] [US1] Escrever testes em `frontend/tests/unit/CurationOperationsPage.test.jsx` cobrindo novos filtros de status (`already_matched`, `invalid`, `missing_record`, `superseded`) e exibição de `report_source_value` (`conflict`) e `report_reason` (`invalid`)
- [X] T011 [P] [US3] Escrever teste em `frontend/tests/unit/SyncPanel.test.jsx` verificando exibição do resumo de reconciliação de curadoria quando `summary.curation_report` reportar atualizações ou operações reaplicadas

### Implementation for UI

- [X] T012 [P] [US1] Atualizar `frontend/src/components/CurationOperationsPage.jsx` com filtros para todos os status do relatório e blocos de revisão de `report_source_value` (`conflict`) e `report_reason` (`invalid`)
- [X] T013 [P] [US3] Atualizar `frontend/src/components/SyncPanel.jsx` e `frontend/src/components/DataControlCenter.jsx` para exibir o resumo conciso de reconciliação (`summary.curation_report`) após importação do Horizon

---

## Phase 5: Polish & Cross-Cutting Concerns

- [X] T014 Executar build de produção do front-end (`npm --prefix frontend run build`) e confirmar 0 erros no `astro check`
- [X] T015 Executar suíte completa de testes front-end (`npm --prefix frontend test -- --run`) e Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) validando todos os cenários do `specs/048-curation-report-reapply/quickstart.md`
