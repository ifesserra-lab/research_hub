# Tasks: Correção de Mapeamento de `horizon_id` em `initiatives` e `advisorships`

**Input**: Design documents from `specs/051-fix-initiatives-advisorships-horizon-id/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/horizon-id-mapping.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` → `US2` + `US3` → Polish).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `051-fix-initiatives-advisorships-horizon-id`

---

## Phase 2: User Story 1 — Lookup Multi-Tipo de `horizon_id` em `initiatives` e `advisorships` (Priority: P1) 🎯 MVP

**Goal**: Corrigir a consulta ao `horizon_ids_canonical.json` durante a importação de `exports_canonical.zip` na aba Horizon: `hv2_initiatives` tenta `initiative` e faz fallback para `advisorship`; `hv2_advisorships` consulta como `initiative`.

**Independent Test**: Importar um `exports_canonical.zip` contendo projetos e orientações em `initiatives`, linhas em `advisorships` com entrada `initiative` no catálogo e uma linha genuinamente ausente, confirmando que somente a ausência real aparece no `HorizonIdImportReport`.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T002 [P] [US1] Escrever testes em `src-tauri/src/import.rs` importando `initiatives` (com projetos `initiative:...` e orientações `advisorship:...`) e `advisorships` (com projetos `initiative:...`) e validando que somente linhas genuinamente ausentes do catálogo aparecem em `horizon_id_report`

### Implementation for User Story 1

- [X] T003 [US1] Implementar `EntityDef::horizon_lookup_entity_types(&self)` em `src-tauri/src/registry.rs` (`hv2_initiatives` → `&["initiative", "advisorship"]`, `hv2_advisorships` → `&["initiative"]`, demais → slice com `horizon_entity_type()`)
- [X] T004 [US1] Atualizar a resolução de `horizon_id` em `import_archive_with_defs` (`src-tauri/src/import.rs`) para percorrer `def.horizon_lookup_entity_types()`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib import::` passando 100%.

---

## Phase 3: User Stories 2 & 3 — `entity_type` Real do `horizon_id`, Edição Local-Only em `advisorship` e Aviso na UI (Priority: P1/P2)

**Goal**: Derivar o `entity_type` real a partir do prefixo do `horizon_id` nas operações de curadoria (`initiative:...` mesmo quando editado em `hv2_advisorships`) e salvar alterações em registros `advisorship:...` apenas na base local (sem exigir `reason` nem gravar operação em `hv2_curation_operations`), exibindo aviso claro em `EntityForm.jsx`.

**Independent Test**: Editar um projeto em `advisorships` com `horizon_id = "initiative:..."` confirmando gravação com `entity_type = "initiative"`; editar uma orientação em `initiatives` com `horizon_id = "advisorship:..."` confirmando atualização local sem operação gravada; validar em `EntityForm.test.jsx` o aviso explícito e a dispensa de `reason`.

### Tests for User Stories 2 & 3 (TDD — Red First) ⚠️

- [X] T005 [P] [US2] Escrever testes em `src-tauri/src/curation_domain.rs` cobrindo `entity_type_from_horizon_id`, gravação de `entity_type = "initiative"` ao editar projeto em `advisorships` com `horizon_id = "initiative:..."`, e edição apenas local (sem `reason` obrigatório e sem operação gravada) para registro em `initiatives` com `horizon_id = "advisorship:..."`
- [X] T006 [P] [US3] Escrever teste em `frontend/tests/unit/EntityForm.test.jsx` verificando exibição do aviso de edição apenas local e dispensa do campo obrigatório `reason` quando `horizon_id` começa com `advisorship:`

### Implementation for User Stories 2 & 3

- [X] T007 [US2] Implementar `entity_type_from_horizon_id`, uso do `effective_entity_type` e caminho local-only para `advisorship` em `apply_set_field_edit`, além do fallback `initiatives` ↔ `advisorships` em `find_hv2_row_id_by_horizon_id` em `src-tauri/src/curation_domain.rs`
- [X] T008 [P] [US3] Atualizar `frontend/src/components/EntityForm.jsx` para exibir aviso explícito e não exigir `reason` quando `horizon_id` começar com `advisorship:`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib curation_domain::` e `npm --prefix frontend test -- --run` passando 100%.

---

## Phase 4: Polish & Cross-Cutting Concerns

- [X] T009 Executar build de produção do front-end (`npm --prefix frontend run build`) confirmando 0 erros no `astro check`
- [X] T010 Executar suíte completa front-end (`npm --prefix frontend test -- --run`) e Rust (`cargo test --manifest-path src-tauri/Cargo.toml`)
- [X] T011 Validar todos os cenários do `specs/051-fix-initiatives-advisorships-horizon-id/quickstart.md`
