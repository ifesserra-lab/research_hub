# Tasks: Envio de Operações de Curadoria ao `horizon_etl` (`horizon_curations.json`)

**Input**: Design documents from `specs/047-curation-github-upload/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/curation-github-upload.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` → `US2` → `US3`).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `047-curation-github-upload` (herdando `046-curation-merge-operation`)

---

## Phase 2: User Story 2 & 3 — Validação da Spec 046 e Barreira LGPD (Pré-requisito de Segurança)

**Goal**: Garantir localmente, antes de qualquer envio remoto, que todas as operações respeitam a allowlist da spec 046 (`person.campus`, `research_group.campus`, `initiative.campus` com `campus:*`; `person.name`, `organization.name`; `initiative.status` nos 5 status canônicos; `merge` em `person`/`organization`/`research_group`), não contêm PII (CPF, telefone, e-mail) em `new_value`/`old_value`/`reason` e sanitizam `author` para não expor e-mail pessoal.

**Independent Test**: Executar testes unitários de `validate_operation_for_etl`, `detect_pii_in_text`, `sanitize_public_author` e `build_curations_json` em `curation_domain.rs` cobrindo casos válidos, rejeições spec 046, rejeições LGPD e ausência de falsos positivos (anos, portarias, IDs Lattes de 16 dígitos).

### Tests for User Stories 2 & 3 (TDD — Red First) ⚠️

- [X] T002 [P] [US2] Escrever testes em `src-tauri/src/curation_domain.rs` validando a allowlist da spec 046 (`person.campus`, `research_group.campus`, `initiative.campus` com `campus:*`; `person.name`, `organization.name`; `initiative.status` ∈ `{Active, Concluded, In Progress, Cancelled, Unknown}`; `merge` em `person`/`organization`/`research_group`) e rejeições de campos/status/entidades inválidos
- [X] T003 [P] [US3] Escrever testes em `src-tauri/src/curation_domain.rs` validando bloqueio LGPD (CPF formatado e 11 dígitos isolados, telefones brasileiros, e-mails em `new_value`/`old_value`/`reason`), ausência de falsos positivos em anos (`2024`), portarias (`123/2024`) e Lattes de 16 dígitos (`0059221043399777`), e sanitização de `author` (`admin@admin.com` → `admin`)

### Implementation for User Stories 2 & 3

- [X] T004 [US2] Implementar `validate_operation_for_etl` e `ALLOWED_INITIATIVE_STATUSES` em `src-tauri/src/curation_domain.rs`
- [X] T005 [US3] Implementar `detect_pii_in_text` (CPF, telefone, e-mail) e `sanitize_public_author` integrados à validação pré-envio em `src-tauri/src/curation_domain.rs`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib curation_domain::` passando com 100% de cobertura da spec 046 e LGPD.

---

## Phase 3: User Story 1 - Publicar `data/curation/horizon_curations.json` no GitHub e promover `pending → sent` (Priority: P1) 🎯 MVP

**Goal**: No upload do `horizon_v2`, ler/mesclar `data/curation/horizon_curations.json` da branch base remota (quando existir) com as operações locais em ordem de `created_at`, enviar exclusivamente esse JSON em nova branch (ou branch selecionada) e promover `pending → sent` somente após confirmação do commit remoto.

**Independent Test**: Via `wiremock` em `sync_github.rs`, testar envio de `horizon_v2` (com e sem arquivo remoto pré-existente), confirmar payload `{"format_version": 1, "operations": [...]}` ordenado por `created_at`, promoção `pending → sent` em sucesso, preservação de `pending` em falha HTTP, bloqueio sem `pending` e bloqueio de validação spec 046/LGPD sem chamada HTTP de escrita.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T006 [P] [US1] Escrever/atualizar testes em `src-tauri/src/sync_domain.rs` validando que `horizon_v2` exige extensão `.json` em `validate_path` e assume automaticamente `data/curation/horizon_curations.json` em `effective_project_config` quando o caminho salvo estiver vazio ou terminar em `.zip` (mantendo `horizon` legado `.zip`)
- [X] T007 [P] [US1] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo `build_curations_json` (formato `{"format_version": 1, "operations": [...]}`, união por `op_id` com arquivo remoto existente, ordenação por `(created_at, op_id)`, remoção de campos internos locais) e `mark_operations_sent`
- [X] T008 [P] [US1] Escrever testes de integração com `wiremock` em `src-tauri/src/sync_github.rs` cobrindo `upload_horizon_v2_curation_with_options`: envio em nova branch com união remota + promoção `pending → sent`, preservação de `pending` em erro HTTP, bloqueio quando não há `pending`, e bloqueio LGPD/spec 046 sem requisição de escrita
- [X] T009 [P] [US1] Escrever testes em `frontend/tests/unit/SyncPanel.test.jsx` e `frontend/tests/unit/CurationOperationsPage.test.jsx` cobrindo placeholder `data/curation/horizon_curations.json`, exibição de `sent_operations` no sucesso do upload `horizon_v2` e botão/atalho **"Enviar correções ao GitHub"** em `/horizon/curadoria`

### Implementation for User Story 1

- [X] T010 [US1] Implementar `build_curations_json`, `load_all_operations_chronological` e `mark_operations_sent` em `src-tauri/src/curation_domain.rs`
- [X] T011 [US1] Atualizar `validate_path` e `effective_project_config` para `horizon_v2` (`DEFAULT_HORIZON_V2_CURATION_PATH = "data/curation/horizon_curations.json"`) em `src-tauri/src/sync_domain.rs`
- [X] T012 [US1] Adicionar `sent_operations: Option<usize>` em `UploadResult`, implementar `GitHubClient::fetch_file_bytes` e `upload_horizon_v2_curation_with_options` em `src-tauri/src/sync_github.rs`
- [X] T013 [US1] Atualizar `sync_upload` para `project == "horizon_v2"` em `src-tauri/src/commands.rs` delegando a `sync_github::upload_horizon_v2_curation_with_options`
- [X] T014 [P] [US1] Atualizar `frontend/src/components/SyncPanel.jsx` (placeholder `data/curation/horizon_curations.json`, texto explicativo de PR de curadoria e contagem de operações enviadas) e `frontend/src/components/CurationOperationsPage.jsx` (atalho **"Enviar correções ao GitHub"** quando `counts.pending > 0`)

**Checkpoint**: User Stories 1, 2 e 3 completas e verificadas.

---

## Phase 4: Polish & Cross-Cutting Concerns

- [X] T015 Executar build de produção do front-end (`npm --prefix frontend run build`) e confirmar 0 erros no `astro check`
- [X] T016 Executar suíte completa de testes front-end (`npm --prefix frontend test -- --run`) e Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) confirmando 100% de aprovação sem regressões
- [X] T017 Validar todos os cenários do `specs/047-curation-github-upload/quickstart.md`
