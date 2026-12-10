---
description: "Task list for 053-fix-macos-release-workflow (Issue #15)"
---

# Tasks: Correção da Geração de Instalador macOS no Workflow de Release

**Input**: Design documents from `/specs/053-fix-macos-release-workflow/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/release-workflow-contract.md`

**Tests**: Obrigatórios (TDD estrito pela Constituição do projeto).

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

**Purpose**: Confirmar estado atual do workflow e executor Vitest.

- [X] T001 Inspecionar `.github/workflows/release.yml` e confirmar execução base do Vitest (`npm --prefix frontend test -- tests/unit/SyncPanel.test.jsx`)

---

## Phase 2: User Story 1 - Garantir runner estável e limite de tempo adequado para o build macOS universal (Priority: P1) 🎯 MVP

**Goal**: Usar `macos-14` com `timeout-minutes` explícito (`30` em `test`, `90` em `build`) mantendo `fail-fast: false`, `universal-apple-darwin` e as matrizes Windows/Linux intactas.

**Independent Test**: Executar `npm --prefix frontend test -- tests/unit/releaseWorkflow.test.js` validando runner `macos-14`, `timeout-minutes` e matriz preservada.

### Tests for User Story 1 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T002 [US1] Criar suíte TDD `frontend/tests/unit/releaseWorkflow.test.js` validando em `.github/workflows/release.yml`: ausência de `macos-latest`, presença de `macos-14`, alvo `universal-apple-darwin` com bundles `app,dmg`, `timeout-minutes` explícito (`>= 30` em `test` e `>= 60` em `build`), `fail-fast: false`, e preservação de `windows-latest` (`msi,nsis`) e `ubuntu-latest` (`deb,rpm,appimage`)

### Implementation for User Story 1

- [X] T003 [US1] Atualizar `.github/workflows/release.yml` para substituir `macos-latest` por `macos-14` e configurar `timeout-minutes: 30` no job `test` e `timeout-minutes: 90` no job `build`

**Checkpoint**: US1 validada com testes verdes.

---

## Phase 3: User Story 2 - Permitir reexecução manual direcionada para tag existente e plataforma específica (Priority: P1) 🎯 MVP

**Goal**: Permitir disparar manualmente (`workflow_dispatch`) informando `tag` opcional (ex.: `v1.6.0`) e `platform` (`all`, `macos`, `windows`, `linux`) para fazer checkout da tag em `test` e `build`, compilar apenas a plataforma escolhida e anexar os instaladores à release da tag informada (ou gerar artifacts quando `tag` estiver vazia).

**Independent Test**: Verificar via `frontend/tests/unit/releaseWorkflow.test.js` os inputs de `workflow_dispatch`, o filtro `if` da matriz, o `ref` de checkout e os parâmetros `tagName`/`releaseName` em `tauri-action@v0`.

### Tests for User Story 2 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T004 [US2] Adicionar testes TDD em `frontend/tests/unit/releaseWorkflow.test.js` verificando `workflow_dispatch.inputs.tag` (string, `required: false`, `default: ""`), `workflow_dispatch.inputs.platform` (`choice` com `all`/`macos`/`windows`/`linux`, `default: "all"`), `key` na matriz + condição `if` do job `build`, checkout de `refs/tags/${{ inputs.tag }}` em `test` e `build`, e `tagName`/`releaseName` em `tauri-action@v0` cobrindo `workflow_dispatch` com `inputs.tag`

### Implementation for User Story 2

- [X] T005 [US2] Atualizar `.github/workflows/release.yml` para adicionar `workflow_dispatch.inputs` (`tag` e `platform`), `ref` de checkout condicional em `test` e `build`, `key` (`macos`/`windows`/`linux`) + `if` no job `build`, e `tagName`/`releaseName`/artifact upload compatíveis com `workflow_dispatch` com ou sem `tag`

**Checkpoint**: US1 e US2 completas.

---

## Phase 4: User Story 3 - Validação automatizada da estrutura do workflow de Release (Priority: P2)

**Goal**: Garantir validade sintática YAML do workflow além das asserções estruturais.

**Independent Test**: Parser YAML valida `.github/workflows/release.yml` sem erros.

- [X] T006 [US3] Validar sintaxe YAML de `.github/workflows/release.yml` (via `python3 -c "import yaml..."` ou parser equivalente) e confirmar aprovação de `frontend/tests/unit/releaseWorkflow.test.js`

---

## Phase 5: Polish & Cross-Cutting Concerns

- [X] T007 Executar suíte completa (`npm --prefix frontend test` e `cargo test --manifest-path src-tauri/Cargo.toml`) confirmando zero falhas

---

## Dependencies & Execution Order

- `T001` → `T002` → `T003` → `T004` → `T005` → `T006` → `T007`.
- Como `T002`–`T006` atuam sobre apenas 2 arquivos (`frontend/tests/unit/releaseWorkflow.test.js` e `.github/workflows/release.yml`), a execução sequencial garante ciclo TDD Red → Green limpo.

## Implementation Strategy

### MVP First (`US1 + US2`)
1. `T001`–`T003`: Estabiliza runner macOS (`macos-14`) e `timeout-minutes`.
2. `T004`–`T005`: Habilita disparo manual (`tag = v1.6.0`, `platform = macos`) para recuperar o instalador macOS ausente.
3. `T006`–`T007`: Valida sintaxe YAML e suíte completa sem regressões.
