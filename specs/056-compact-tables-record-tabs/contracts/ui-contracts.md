# UI Contracts: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Feature**: `056-compact-tables-record-tabs` | **Date**: 2026-12-17

## 1. `frontend/src/utils/compactColumns.js`

```js
getDefaultVisibleColumns(allColumns: string[], entityName?: string): string[]
// Retorna as colunas essenciais padrão (3 a 4 colunas) filtradas pelas existentes em allColumns.

getPrimaryClickColumn(visibleColumns: string[], allColumns?: string[]): string | null
// Retorna o nome da coluna principal clicável na ordem:
// 'name' -> 'title' -> 'titulo' -> 'institution_name' -> 'role_function' -> 'id' -> visibleColumns[0] -> allColumns[0] -> null.

getRecordTabLabel(entity: object, primaryCol?: string | null): string
// Retorna rótulo legível para a aba do registro:
// valor textual de primaryCol / name / title / titulo, ou `#${entity.id}` se vazio, ou 'Novo Registro'.
```

## 2. `frontend/src/hooks/useRecordTabs.js`

```js
const {
  tabs,            // RecordTab[]
  activeTabKey,    // 'list' | string
  activeTab,       // RecordTab | null
  openTab,         // (item, meta?) => void
  openNewTab,      // () => void
  activateTab,     // (tabKey) => void
  markDirty,       // (tabKey, isDirty?: boolean) => void
  updateTab,       // (tabKey, nextItem, meta?) => void
  closeTab,        // (tabKey, { force?: boolean }?) => boolean
  closeByRecordId, // (recordId) => void
} = useRecordTabs({ primaryCol, confirmDiscard });
```

- `confirmDiscard` padrão usa `window.confirm('Existem alterações não salvas nesta aba. Deseja fechar mesmo assim?')` (injetável para testes).

## 3. `frontend/src/components/RecordTabsBar.jsx`

Props:
- `tabs: RecordTab[]`
- `activeTabKey: string`
- `listLabel?: string` (padrão `'Listagem'`)
- `onSelectTab: (tabKey: string) => void`
- `onCloseTab: (tabKey: string) => void`

Requisitos de acessibilidade e UI:
- Container com `role="tablist"` e rolagem horizontal suave (`overflow-x-auto`) quando houver muitas abas.
- Aba fixa `'list'` com `role="tab"`, `aria-selected={activeTabKey === 'list'}` e sem botão de fechar.
- Cada aba de registro com `role="tab"`, `aria-selected={activeTabKey === tab.tabKey}`, texto truncado (`max-w-[180px] truncate`), `title={tab.label}`, indicador visual `•` quando `tab.dirty === true` e botão dedicado `<button type="button" aria-label={`Fechar aba ${tab.label}`}>×</button>`.

## 4. `frontend/src/components/EntityTable.jsx`

Props mantidas e estendidas (retrocompatíveis):
- `entities`, `entityName`, `columns`, `fields`, `sortCol`, `sortOrder`, `onSort`, `onEdit`, `onDelete`, `onMerge`, `onLink`, `requireMergeReason`

Comportamento contratual:
- **Coluna de ações**: contém **apenas** `Deletar` e `Vincular` (o botão `Visualizar` NÃO deve ser renderizado).
- **Célula da coluna principal**: renderizada como `<button type="button" onClick={() => onEdit(entity)} ...>` com realce visual de link interativo e fallback `#${entity.id}` quando vazia.
- **Botão `"Colunas"`**: renderizado acima da tabela (ao lado de `"Fundir Selecionados"`), abrindo um popover com checkboxes para cada coluna de `columns`, bloqueando o desmarque da coluna principal clicável e oferecendo `"Restaurar padrão compacto"`.
- **Estado padrão**: inicializa `visibleColumns` com `getDefaultVisibleColumns(columns, entityName)` (e atualiza se `entityName`/`columns` mudar).
