---

description: "Lista de tarefas TDD para Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba"
---

# Tasks: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Input**: Design documents from `/specs/056-compact-tables-record-tabs/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/ui-contracts.md`, `quickstart.md`

**Tests**: **OBRIGATÓRIOS** (Princípio I da Constituição — TDD estrito: escrever testes primeiro, ver falhar [Red], implementar até passar [Green] e refatorar).

**Organization**: Tarefas organizadas por User Story (`US1` → `US2` → `US3`) para entrega incremental e validação independente.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode rodar em paralelo (arquivos diferentes, sem dependências incompletas)
- **[Story]**: User Story correspondente (`[US1]`, `[US2]`, `[US3]`)
- Todos os caminhos de arquivo são exatos a partir da raiz do repositório.

---

## Phase 1: Setup

**Purpose**: Verificar baseline verde do frontend antes das alterações.

- [X] T001 Verificar baseline verde executando `npm test` em `frontend/`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Utilitário puro de resolução de colunas compactas, coluna principal clicável e rótulo de aba reutilizado por todas as User Stories.

**⚠️ CRITICAL**: Nenhuma User Story pode iniciar antes desta fase passar em `npm test`.

### Tests (TDD — Red First)

- [X] T002 [P] Escrever testes unitários em `frontend/tests/unit/compactColumns.test.js` cobrindo `getDefaultVisibleColumns` (`researchers`/`students` → `['id', 'name', 'campus']`, `initiatives`/`advisorships` → `['id', 'name', 'status', 'campus']`, `articles`/`research_productions`/`awards` → `['id', 'title', 'year', 'campus']`, `Ações do SRC` → `['titulo', 'processo', 'coordenador']`, máximo 4 colunas e interseção preservando ordem de `allColumns`), `getPrimaryClickColumn` (`name` → `title` → `titulo` → `institution_name` → `role_function` → `id` → fallback) e `getRecordTabLabel` (valor textual, fallback `#${id}` quando vazio, `'Novo Registro'` quando sem id)

### Implementation (Green)

- [X] T003 [P] Implementar `getDefaultVisibleColumns`, `getPrimaryClickColumn` e `getRecordTabLabel` em `frontend/src/utils/compactColumns.js` até `frontend/tests/unit/compactColumns.test.js` passar

**Checkpoint**: `npm test -- compactColumns` verde.

---

## Phase 3: User Story 1 - Listagem Compacta com Informações Essenciais (Priority: P1) 🎯 MVP

**Goal**: Exibir por padrão apenas 3 a 4 colunas essenciais em todas as tabelas de Horizon, Horizon Legacy e Ações SRC, eliminando rolagem horizontal, com botão discreto `"Colunas"` para reexibir/ocultar colunas secundárias temporariamente e restaurar o padrão compacto sem perder nenhum dado.

**Independent Test**: Renderizar `EntityTable` com todas as 11 colunas de `researchers` (ou 5 de `Ações do SRC`) e confirmar que apenas as colunas essenciais padrão aparecem inicialmente, que o botão `"Colunas"` alterna colunas secundárias mantendo a coluna principal travada, e que `"Restaurar padrão compacto"` volta ao conjunto padrão.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T004 [P] [US1] Escrever testes em `frontend/tests/unit/EntityTable.test.jsx` verificando que `EntityTable` exibe por padrão apenas as colunas compactas (`id`, `name`, `campus` para `researchers`), ocultando as secundárias sem perdê-las, e que o botão `"Colunas"` permite marcar/desmarcar colunas secundárias, impede desmarcar a coluna principal clicável (checkbox travado) e restaura o padrão compacto ao clicar em `"Restaurar padrão compacto"`

### Implementation for User Story 1 (Green)

- [X] T005 [US1] Implementar estado padrão de colunas compactas e popover discreto `"Colunas"` (com bloqueio da coluna principal e botão `"Restaurar padrão compacto"`) em `frontend/src/components/EntityTable.jsx`

**Checkpoint**: User Story 1 funcional e validável independentemente com `npm test -- EntityTable`.

---

## Phase 4: User Story 2 - Acesso aos Detalhes pelo Clique no Nome sem Botão "Visualizar" (Priority: P1)

**Goal**: Remover o botão `"Visualizar"` da coluna de ações e tornar o nome/título (ou identificador principal com fallback `#${id}`) um botão clicável acessível diretamente na célula da tabela, preservando `Deletar`, `Vincular` e seleção múltipla para fusão.

**Independent Test**: Inspecionar linhas renderizadas em `EntityTable`, confirmar ausência do botão `"Visualizar"`, acionar o botão da coluna principal por clique e teclado (`Enter`/`Space`), confirmar chamada de `onEdit(entity)`, e validar funcionamento normal de `Deletar`, `Vincular` e checkbox de fusão.

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T006 [P] [US2] Adicionar testes em `frontend/tests/unit/EntityTable.test.jsx` verificando que o botão `"Visualizar"` não existe na coluna de ações, que a célula da coluna principal é renderizada como `<button type="button">` acessível acionando `onEdit(entity)`, que registros com nome vazio exibem fallback `#${entity.id}` clicável, e que `Deletar`, `Vincular` e seleção múltipla para fusão continuam funcionando

### Implementation for User Story 2 (Green)

- [X] T007 [US2] Remover o botão `"Visualizar"` da coluna de ações e renderizar a célula da coluna principal como `<button type="button">` clicável com realce visual interativo e fallback `#${entity.id}` em `frontend/src/components/EntityTable.jsx`

**Checkpoint**: User Stories 1 e 2 completas e testáveis independentemente em `EntityTable`.

---

## Phase 5: User Story 3 - Abertura dos Dados do Registro em Nova Aba Dedicada (Priority: P1)

**Goal**: Abrir os detalhes completos e edição de cada registro clicado em uma barra de abas interna no topo da tela (`Listagem` fixa + abas individuais por registro) em **Horizon**, **Horizon Legacy** e **Ações SRC**, permitindo múltiplas abas simultâneas, deduplicação por `recordId`, preservação integral do estado da tabela, confirmação de descarte em abas com alterações não salvas, sincronização automática ao salvar e fechamento automático ao excluir.

**Independent Test**: Clicar em dois registros distintos na tabela de `EntityPage` e `SrcAcoesPage`, verificar abertura de duas abas dedicadas ao lado de `"Listagem"`, clicar novamente no mesmo registro confirmando foco sem duplicar, alternar para `"Listagem"` verificando busca/filtros/página preservados, testar aviso de descarte ao fechar aba suja e verificar atualização da tabela ao salvar.

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T008 [P] [US3] Escrever testes unitários em `frontend/tests/unit/useRecordTabs.test.js` cobrindo `openTab` (nova aba e deduplicação por `recordId`), `openNewTab`, `activateTab`, `markDirty`, `updateTab`, `closeTab` (confirmação `confirmDiscard` quando `dirty === true`, cancelamento mantendo aba aberta e retorno de foco para aba vizinha ou `'list'`) e `closeByRecordId`
- [X] T009 [P] [US3] Escrever testes de componente em `frontend/tests/unit/RecordTabsBar.test.jsx` cobrindo `role="tablist"`, aba fixa `'list'` sem botão de fechar, abas dinâmicas com `role="tab"`, `aria-selected`, truncamento (`max-w-[180px] truncate`) com `title`, indicador `•` quando `dirty === true`, e acionamento de `onSelectTab` / `onCloseTab` via clique e teclado

### Implementation for User Story 3 (Core Hook & Bar)

- [X] T010 [P] [US3] Implementar hook `useRecordTabs` em `frontend/src/hooks/useRecordTabs.js` conforme `contracts/ui-contracts.md`
- [X] T011 [P] [US3] Implementar componente `RecordTabsBar` em `frontend/src/components/RecordTabsBar.jsx` conforme `contracts/ui-contracts.md`

### Integration Tests & Wiring (`EntityPage` e `SrcAcoesPage`)

- [X] T012 [US3] Atualizar `frontend/tests/unit/EntityPage.curation.test.jsx` substituindo cliques em `"Visualizar"` por cliques diretos no nome do registro e adicionando cenários de múltiplas abas, deduplicação ao clicar no mesmo registro, preservação do estado da tabela ao retornar para `"Listagem"`, confirmação de descarte ao fechar aba suja, atualização após salvar e fechamento automático de aba ao deletar
- [X] T013 [US3] Integrar `useRecordTabs` e `RecordTabsBar` em `frontend/src/components/EntityPage.jsx`, mantendo o bloco da listagem montado (`hidden` quando outra aba está ativa), conectando deep-link `?openId=`, `"Novo Registro"`, `onChangeCapture` (dirty), `handleSave` e `handleDelete`
- [X] T014 [US3] Atualizar `frontend/tests/unit/SrcAcoesPage.curation.test.jsx` substituindo cliques em `"Visualizar"` por cliques diretos no título da ação e validando abertura em nova aba com `EntityForm` + `ParticipacoesEditor` isolados por aba, `vinculo` preservado por aba, confirmação de descarte em aba suja e fechamento automático ao excluir
- [X] T015 [US3] Integrar `useRecordTabs` e `RecordTabsBar` em `frontend/src/components/SrcAcoesPage.jsx` (incluindo `meta.vinculo` por aba e `ParticipacoesEditor` dentro da aba ativa da ação)

**Checkpoint**: Todas as 3 User Stories integradas em Horizon, Horizon Legacy e Ações SRC.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Build estático, validação completa de regressão Rust/Frontend e verificação final do quickstart.

- [X] T016 Executar `npm test && npm run build` em `frontend/` validando todos os testes unitários e a geração estática de todas as páginas
- [X] T017 Executar `cargo test` em `src-tauri/` validando zero regressão nas 49 rotas embarcadas, curadoria e exportações canônicas
- [X] T018 Revisar checklist de validação em `specs/056-compact-tables-record-tabs/quickstart.md` confirmando atendimento a `SC-001`..`SC-005`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Sem dependências — inicia imediatamente (`T001`).
- **Foundational (Phase 2)**: Depende de `T001` — **BLOQUEIA** US1, US2 e US3 (`T002` → `T003`).
- **User Story 1 (Phase 3)**: Depende de Phase 2 (`T004` → `T005`).
- **User Story 2 (Phase 4)**: Depende de Phase 3 em `EntityTable.jsx` (`T006` → `T007`).
- **User Story 3 (Phase 5)**: Depende de Phase 2 e Phase 4 (`T008`/`T009` → `T010`/`T011` → `T012`/`T013` e `T014`/`T015`).
- **Polish (Phase 6)**: Depende de todas as User Stories concluídas (`T016` → `T017` → `T018`).

### Parallel Opportunities

- **Phase 2**: `T002` (testes) e `T003` (implementação após falha do teste) isolados em `compactColumns`.
- **Phase 5**: `T008` (`useRecordTabs.test.js`) e `T009` (`RecordTabsBar.test.jsx`) em paralelo; depois `T010` (`useRecordTabs.js`) e `T011` (`RecordTabsBar.jsx`) em paralelo; por fim a integração de `EntityPage` (`T012`→`T013`) pode correr em paralelo com `SrcAcoesPage` (`T014`→`T015`).

---

## Parallel Example: User Story 3

```bash
# Testes de unidade/componente em paralelo (Red):
Task: "T008 [P] [US3] Escrever testes unitários em frontend/tests/unit/useRecordTabs.test.js"
Task: "T009 [P] [US3] Escrever testes de componente em frontend/tests/unit/RecordTabsBar.test.jsx"

# Implementação em paralelo (Green):
Task: "T010 [P] [US3] Implementar hook useRecordTabs em frontend/src/hooks/useRecordTabs.js"
Task: "T011 [P] [US3] Implementar componente RecordTabsBar em frontend/src/components/RecordTabsBar.jsx"
```

---

## Implementation Strategy

### MVP First (User Story 1 + User Story 2)

1. Concluir Phase 1 (`T001`) + Phase 2 (`T002`–`T003`).
2. Concluir Phase 3 (`US1` — Listagem Compacta com popover `"Colunas"`) e Phase 4 (`US2` — Clique no nome sem botão `"Visualizar"`).
3. Validar `npm test -- compactColumns EntityTable`.

### Incremental Delivery

1. Entregar `US1` + `US2` sobre `EntityTable.jsx`.
2. Entregar `US3` (`useRecordTabs` + `RecordTabsBar` + integração em `EntityPage.jsx` e `SrcAcoesPage.jsx`).
3. Validar suíte completa (`npm test && npm run build` + `cargo test`) na Phase 6.
