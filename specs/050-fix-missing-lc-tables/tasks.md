# Tasks: Correção de Falha na Importação com Tabelas de Listagens Ausentes (`no such table: lc_arquivos`)

**Input**: Design documents from `specs/050-fix-missing-lc-tables/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/db-resilience.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` + `US3` → `US2` → Polish).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `050-fix-missing-lc-tables`

---

## Phase 2: User Stories 1 & 3 — Snapshot Pré-Importação Defensivo e Proteção LGPD (`src-tauri/src/import.rs`) (Priority: P1/P2) 🎯 MVP

**Goal**: Garantir que `snapshot_with_prefix` limpe apenas as tabelas `lc_*` que efetivamente existem na cópia do banco (consultando `sqlite_master`), evitando falhas `"no such table: lc_arquivos"` sem enfraquecer a remoção de dados pessoais quando as tabelas existem.

**Independent Test**: Executar testes unitários em `src-tauri/src/import.rs` importando `exports_canonical.zip` (Horizon e Horizon v2) em banco sem tabelas `lc_*` (todas ou parte delas) e verificando também que bancos com `lc_*` populadas geram snapshots com todas as `lc_*` vazias.

### Tests for User Stories 1 & 3 (TDD — Red First) ⚠️

- [X] T002 [P] [US1] Escrever testes em `src-tauri/src/import.rs` importando `exports_canonical.zip` (Horizon e Horizon v2) em banco sem tabelas `lc_*` (todas removidas e remoção parcial) e validando que `snapshot_with_prefix` e a importação concluem sem erro
- [X] T003 [P] [US3] Escrever teste em `src-tauri/src/import.rs` validando que quando as tabelas `lc_*` existem e contêm registros, o snapshot gerado por `snapshot_with_prefix` continua limpando integralmente os dados pessoais dessas tabelas

### Implementation for User Stories 1 & 3

- [X] T004 [US1] Atualizar `snapshot_with_prefix` em `src-tauri/src/import.rs` para consultar `sqlite_master` (`type = 'table' AND name = ?1`) na conexão `dest` antes de executar `DELETE FROM {tabela}` para cada tabela de `registry::listagens_cota_tables()`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib import::` passando 100%.

---

## Phase 3: User Story 2 — Autoverificação e Reparo Idempotente na Abertura do Banco (`src-tauri/src/db.rs`) (Priority: P1)

**Goal**: Ao inicializar o banco local (`db::initialize` / `db::migrate`), verificar todas as migrações idempotentes de criação de tabelas (`003`, `004`, `007`, `008`, `009`, `011`) já cobertas pelo `user_version`, registrar aviso via `log::warn!` e reaplicar apenas as migrações que possuam alguma tabela ausente, preservando 100% dos dados existentes.

**Independent Test**: Abrir com `db::initialize` um arquivo `hub.db` marcado em `user_version = 11` sem as 4 tabelas `lc_*` (e sem `hv2_curation_operations`) contendo dados em `admins`/`campuses`, confirmar que todas as tabelas ausentes são recriadas, os dados existentes são preservados e uma segunda abertura é idempotente.

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T005 [P] [US2] Escrever testes em `src-tauri/src/db.rs` abrindo via `db::initialize` um banco `user_version = 11` sem as tabelas `lc_*` (e sem `hv2_curation_operations`) e confirmando recriação automática de todas as tabelas faltantes preservando dados existentes e idempotência em reabertura

### Implementation for User Story 2

- [X] T006 [US2] Implementar `IDEMPOTENT_TABLE_MIGRATIONS` (`003`, `004`, `007`, `008`, `009`, `011`) e `verify_and_repair_schema` chamado ao final de `db::migrate` em `src-tauri/src/db.rs` com `log::warn!`

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib db::` passando 100%.

---

## Phase 4: Polish & Cross-Cutting Concerns

- [X] T007 Executar suíte completa Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) confirmando 100% de aprovação sem regressões
- [X] T008 Validar todos os cenários do `specs/050-fix-missing-lc-tables/quickstart.md`
