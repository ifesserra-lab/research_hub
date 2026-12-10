---
description: "Task list for 052-curation-nonblocking-validation (Issue #12)"
---

# Tasks: Curadoria Não Bloqueante para Campos Não Aceitos e Operações Inválidas

**Input**: Design documents from `/specs/052-curation-nonblocking-validation/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/curation-nonblocking-api.md`

**Tests**: Obrigatórios (TDD estrito pela Constituição do projeto: escrever testes primeiro, confirmar falha, implementar e validar).

**Organization**: Tarefas organizadas por User Story (`US1`, `US2`, `US3`) para permitir implementação e validação independentes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode rodar em paralelo (arquivos distintos, sem dependência de tarefa incompleta)
- **[Story]**: User Story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup

**Purpose**: Validar a linha de base antes de qualquer alteração.

- [X] T001 Executar linha de base de testes (`cargo test --manifest-path src-tauri/Cargo.toml` e `npm --prefix frontend test`) para confirmar suíte verde antes das alterações

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Estruturas de domínio e retorno IPC compartilhadas pelas histórias de usuário.

- [X] T002 Definir `SkippedCurationOperation` (`op_id`, `summary`, `reason`) em `src-tauri/src/curation_domain.rs` e adicionar `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub skipped_operations: Vec<SkippedCurationOperation>` em `UploadResult` em `src-tauri/src/sync_github.rs`

**Checkpoint**: Estruturas base prontas — as histórias de usuário podem avançar.

---

## Phase 3: User Story 1 - Gravar operações de curadoria apenas para os 6 campos aceitos pelo `horizon_etl` (Priority: P1) 🎯 MVP

**Goal**: Permitir que edições em campos fora dos 6 pares aceitos pelo `horizon_etl` (`person.campus`, `research_group.campus`, `initiative.campus`, `person.name`, `organization.name`, `initiative.status`) atualizem normalmente a base local `hv2_*` sem gravar operações em `hv2_curation_operations` e sem exigir `reason`, além de orientar o curador no formulário.

**Independent Test**: Editar `person.resume` sem `reason` e confirmar atualização local com `0` operações gravadas; editar simultaneamente `person.campus` e `person.resume` com `reason` e confirmar atualização local de ambos com apenas `1` operação `pending` (`person.campus`).

### Tests for User Story 1 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T003 [US1] Adicionar testes unitários TDD em `src-tauri/src/curation_domain.rs` cobrindo: (a) edição isolada de campo não aceito (`person.resume`) sem `reason` atualiza `hv2_researchers` e grava 0 operações em `hv2_curation_operations`; (b) edição mista (`person.campus` + `person.resume`) com `reason` atualiza ambas as colunas locais e grava apenas 1 operação `pending` (`person.campus`); (c) atualizar teste existente que esperava erro em campo não aceito para validar persistência apenas local
- [X] T004 [P] [US1] Adicionar testes Vitest TDD em `frontend/src/components/EntityForm.test.jsx` verificando exibição de `data-testid="horizon-etl-fields-notice"` na edição Horizon, envio sem exigir `reason` quando apenas campo não aceito (`resume`) muda, e exigência de `reason` quando campo aceito (`name`/`campus`) muda

### Implementation for User Story 1

- [X] T005 [US1] Atualizar `apply_set_field_edit` em `src-tauri/src/curation_domain.rs` para particionar `changes` com `etl_accepts_set_field(entity_type, c.field)`, atualizar todas as colunas alteradas em `hv2_*` e exigir `reason`/`horizon_id` + gravar/consolidar `hv2_curation_operations` apenas quando houver alterações aceitas pelo `horizon_etl`
- [X] T006 [US1] Atualizar `frontend/src/components/EntityForm.jsx` para derivar `entity_type` do prefixo de `horizonId`, exibir aviso discreto `data-testid="horizon-etl-fields-notice"` com os campos sincronizáveis e exigir o campo "Motivo da correção" apenas quando pelo menos um campo aceito pelo `horizon_etl` for alterado

**Checkpoint**: US1 completa e testável de forma independente.

---

## Phase 4: User Story 2 - Enviar operações `pending` válidas sem bloquear quando houver operação inválida ou histórica (Priority: P1) 🎯 MVP

**Goal**: Validar exclusivamente operações `pending` no envio ao GitHub, enviando todas as válidas mesmo quando houver operações `pending` inválidas (spec 046 ou LGPD) ou operações históricas (`sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`), promovendo apenas as enviadas e exibindo as ignoradas ao curador.

**Independent Test**: Ter na fila 2 `pending` válidas, 1 `pending` inválida e 1 histórica `invalid`; enviar ao GitHub e confirmar JSON com as 2 válidas, promoção apenas dessas 2 para `sent`, retenção da `pending` inválida e exibição em `skipped_operations` no `SyncPanel`. Quando 0 `pending` válidas restarem, confirmar bloqueio antes de qualquer chamada HTTP.

### Tests for User Story 2 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T007 [US2] Adicionar testes unitários TDD em `src-tauri/src/curation_domain.rs` para `partition_pending_operations_for_upload` cobrindo lote misto com `pending` válidas, `pending` inválidas (campo fora da spec 046 e dado sensível LGPD) e operações históricas `sent`/`applied`/`invalid`
- [X] T008 [P] [US2] Adicionar testes de integração TDD (wiremock) em `src-tauri/src/sync_github.rs` para `upload_horizon_v2_curation_with_options`: (a) 2 `pending` válidas + 1 `pending` inválida + 1 histórica `invalid` publica as 2 válidas, promove apenas elas para `sent`, mantém a inválida em `pending` e preenche `skipped_operations`; (b) 0 `pending` válidas + 1 `pending` inválida falha com `AppError::Validation` sem chamadas HTTP
- [X] T009 [P] [US2] Adicionar teste Vitest TDD em `frontend/src/components/SyncPanel.test.jsx` verificando renderização de `data-testid="skipped-curation-ops"` com resumo e motivo das operações ignoradas e link para `/horizon/curadoria`

### Implementation for User Story 2

- [X] T010 [US2] Implementar `partition_pending_operations_for_upload` (e helper de resumo legível para `SkippedCurationOperation`) em `src-tauri/src/curation_domain.rs`, mantendo `build_curations_json` focado nas operações já selecionadas/validadas
- [X] T011 [US2] Atualizar `upload_horizon_v2_curation_with_options` em `src-tauri/src/sync_github.rs` para particionar apenas `pending` via `partition_pending_operations_for_upload`, abortar antes de qualquer chamada HTTP se `valid_pending.is_empty()`, chamar `build_curations_json(&valid_pending, remote_bytes.as_deref())`, promover apenas os `op_id`s enviados para `sent` e preencher `res.skipped_operations`
- [X] T012 [US2] Atualizar `frontend/src/components/SyncPanel.jsx` para armazenar `res.skipped_operations` no estado da mensagem pós-envio e renderizar o alerta `data-testid="skipped-curation-ops"` com link para `/horizon/curadoria`

**Checkpoint**: US1 e US2 completas e testáveis de forma independente.

---

## Phase 5: User Story 3 - Descartar localmente operações marcadas como `invalid` pelo relatório (Priority: P2)

**Goal**: Permitir remover localmente operações marcadas como `invalid` pelo `curation_report.json` na tela `/horizon/curadoria` sem alterar os dados locais em `hv2_*`.

**Independent Test**: Renderizar `/horizon/curadoria` com 1 operação `invalid` e 1 `sent`; confirmar que o botão "Descartar" aparece apenas na `invalid` e aciona `DELETE /horizon-v2/curation/operations/:opId`, removendo o registro no Rust sem tocar `hv2_*`.

### Tests for User Story 3 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T013 [US3] Adicionar teste unitário TDD em `src-tauri/src/curation_domain.rs` verificando que `undo_pending_operation` remove operação com `status == "invalid"` sem restaurar/alterar a tabela `hv2_*`, enquanto continua recusando `sent`/`applied`
- [X] T014 [P] [US3] Adicionar teste Vitest TDD em `frontend/src/components/CurationOperationsPage.test.jsx` verificando botão **"Descartar"** para linha com `status === 'invalid'` (chamando `DELETE /horizon-v2/curation/operations/:opId` após confirmação) e ausência do botão para `status === 'sent'`

### Implementation for User Story 3

- [X] T015 [US3] Atualizar `undo_pending_operation` em `src-tauri/src/curation_domain.rs` para aceitar `status == "invalid"` além de `"pending"`, removendo a linha de `hv2_curation_operations` sem alterar `hv2_*` quando `status == "invalid"`
- [X] T016 [US3] Atualizar `frontend/src/components/CurationOperationsPage.jsx` para exibir o botão **"Descartar"** nas linhas com `op.status === 'invalid'` usando `handleUndo` com confirmação adequada

**Checkpoint**: Todas as User Stories completas e testáveis de forma independente.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Validação integrada completa (Rust + Frontend + build estático Astro).

- [X] T017 Executar verificação final completa (`npm --prefix frontend test`, `npm --prefix frontend run build` e `cargo test --manifest-path src-tauri/Cargo.toml`) garantindo zero falhas e zero avisos bloqueantes

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)** → bloqueia `US1`, `US2`, `US3`.
- **US1 (Phase 3)**, **US2 (Phase 4)** e **US3 (Phase 5)** dependem apenas de **Phase 2** e podem ser implementadas em sequência (`US1 → US2 → US3`) ou em paralelo por desenvolvedores distintos.
- **Polish (Phase 6)** depende da conclusão de `US1`, `US2` e `US3`.

### Parallel Opportunities

- Dentro de **US1**: `T004` (`EntityForm.test.jsx`) em paralelo com `T003` (`curation_domain.rs`).
- Dentro de **US2**: `T008` (`sync_github.rs`) e `T009` (`SyncPanel.test.jsx`) em paralelo com `T007` (`curation_domain.rs`).
- Dentro de **US3**: `T014` (`CurationOperationsPage.test.jsx`) em paralelo com `T013` (`curation_domain.rs`).

---

## Parallel Example: User Story 2

```bash
# Escrever os 3 testes TDD em paralelo (arquivos distintos):
Task: "T007 [US2] Testes unitários partition_pending_operations_for_upload em src-tauri/src/curation_domain.rs"
Task: "T008 [P] [US2] Testes wiremock upload_horizon_v2_curation_with_options em src-tauri/src/sync_github.rs"
Task: "T009 [P] [US2] Teste Vitest skipped_operations em frontend/src/components/SyncPanel.test.jsx"
```

---

## Implementation Strategy

### MVP First (`US1 + US2`)
1. Concluir Phase 1 (`T001`) + Phase 2 (`T002`).
2. Implementar `US1` (`T003–T006`) e `US2` (`T007–T012`) — elimina imediatamente a criação de novas operações inválidas e destrava qualquer fila existente no envio ao GitHub.
3. Adicionar `US3` (`T013–T016`) para permitir limpeza local de operações marcadas como `invalid` pelo `curation_report.json`.
4. Rodar `T017` para validação end-to-end da suíte completa.
