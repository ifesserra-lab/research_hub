# Data Model: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Feature**: `056-compact-tables-record-tabs` | **Date**: 2026-12-17

> Nota: Esta feature não altera tabelas SQLite, migrações nem structs Rust. Os modelos abaixo descrevem exclusivamente o estado de interface gerenciado no frontend para Horizon, Horizon Legacy e Ações SRC.

## 1. `CompactColumnConfig`

Define o conjunto padrão de colunas visíveis por entidade (3 a 4 colunas essenciais) e o controle opcional de visibilidade temporária na tabela.

### Mapeamento Padrão por Entidade

| Entidade / Chave | Colunas Padrão Visíveis | Coluna Principal Clicável |
|---|---|---|
| `researchers`, `students` | `['id', 'name', 'campus']` | `name` |
| `articles`, `research_productions` | `['id', 'title', 'year', 'campus']` | `title` |
| `awards` | `['id', 'title', 'year', 'campus']` | `title` |
| `initiatives`, `advisorships` | `['id', 'name', 'status', 'campus']` | `name` |
| `groups`, `organizations` | `['id', 'name', 'short_name', 'campus']` | `name` |
| `campuses` | `['id', 'name', 'short_name']` | `name` |
| `fellowships` | `['id', 'name', 'value', 'campus']` | `name` |
| `knowledge_areas`, `languages` | `['id', 'name', 'campus']` | `name` |
| `professional_activities` | `['id', 'institution_name', 'role_function', 'campus']` | `institution_name` |
| `proficiencies` | `['id', 'researcher_id', 'language_id', 'campus']` | `id` |
| `Ações do SRC` | `['titulo', 'processo', 'coordenador']` | `titulo` |
| *Fallback genérico* | Até 4 primeiras colunas de `columns` preservando `id` e coluna principal | `getPrimaryClickColumn` |

### Regras de Validação

- Toda coluna exibida no padrão compacto DEVE existir no array `columns` recebido pela tabela (interseção preservando a ordem definida).
- A coluna principal clicável NUNCA pode ser desmarcada no seletor `"Colunas"` (estado travado).
- Ao clicar em `"Restaurar padrão compacto"`, `visibleColumns` retorna exatamente a `getDefaultVisibleColumns(columns, entityName)`.

## 2. `RecordTab`

Representa uma aba dinâmica aberta para visualização/edição de um registro ou criação de um novo registro.

| Campo | Tipo | Descrição |
|---|---|---|
| `tabKey` | `string` | Identificador único da aba (`record-${id}` para registros existentes; `new-${seq}` para novos registros). |
| `recordId` | `string \| number \| null` | ID persistido do registro (`null` enquanto ainda não salvo). |
| `label` | `string` | Rótulo curto exibido na aba (nome/título do registro, fallback `#${id}` ou `"Novo Registro"`). |
| `item` | `object` | Snapshot atual do registro passado como `initialData` para `EntityForm`. |
| `isNew` | `boolean` | `true` se aberto via botão `"Novo Registro"`. |
| `dirty` | `boolean` | `true` quando há alterações não salvas no formulário da aba. |
| `meta` | `object \| undefined` | Metadados opcionais por contexto (ex.: `vinculo` em `SrcAcoesPage`). |

## 3. `RecordTabsState`

Estado agregado da barra de abas na página da entidade (`EntityPage` e `SrcAcoesPage`).

| Campo | Tipo | Descrição |
|---|---|---|
| `activeTabKey` | `'list' \| string` | `'list'` quando a aba fixa da tabela está ativa, ou o `tabKey` da aba de registro em foco. |
| `tabs` | `RecordTab[]` | Lista ordenada de abas abertas ao lado da aba fixa `"Listagem"`. |

### Transições de Estado

1. **`openTab(item, meta?)`**:
   - Se já existe aba em `tabs` com `recordId === item.id` (e `item.id != null`), ativa essa aba (`activeTabKey = existing.tabKey`) e atualiza `item`/`meta` sem duplicar.
   - Caso contrário, adiciona nova `RecordTab` ao final de `tabs` e define `activeTabKey = newTab.tabKey`.
2. **`openNewTab()`**:
   - Se já existe uma aba `isNew` aberta (ou cria uma nova `new-${seq}`), abre e ativa a aba `"Novo Registro"`.
3. **`activateTab(tabKey)`**:
   - Define `activeTabKey = tabKey`.
4. **`markDirty(tabKey, dirty = true)`**:
   - Atualiza `dirty` apenas da aba `tabKey`.
5. **`updateTabItem(tabKey, nextItem, nextLabel)`**:
   - Atualiza `item`, `recordId`, `isNew: false`, `dirty: false` e `label` após salvar com sucesso.
6. **`closeTab(tabKey)`**:
   - Se `tab.dirty` for `true`, solicita confirmação (`window.confirm`); se cancelado, aborta o fechamento.
   - Remove a aba de `tabs`; se ela era a `activeTabKey`, ativa a aba vizinha anterior ou `'list'`.
7. **`closeByRecordId(recordId)`**:
   - Fecha imediatamente qualquer aba correspondente quando o registro é excluído na listagem.
