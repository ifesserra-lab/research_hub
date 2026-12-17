# Research: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Feature**: `056-compact-tables-record-tabs` | **Date**: 2026-12-17

## 1. Estratégia de Compactação de Colunas (FR-001, FR-002)

- **Decision**: Manter a prop `columns` completa em todas as páginas `.astro` (Horizon e Horizon Legacy) e em `SrcAcoesPage.jsx`, delegando a seleção das colunas visíveis por padrão ao utilitário puro `frontend/src/utils/compactColumns.js` e oferecendo um popover discreto **"Colunas"** em `EntityTable.jsx` (com ação "Restaurar padrão compacto").
- **Rationale**: Preserva 100% da lista completa de colunas disponível para o seletor opcional "Colunas", para o `FilterBuilderBar`, para o `TableAnalyticsPanel` e para o `CustomChartModal`, sem necessidade de duplicar definições de esquema ou alterar qualquer página `.astro`.
- **Alternatives considered**:
  - *Alterar `columns` diretamente nos 30 arquivos `.astro`*: rejeitado porque impediria o botão opcional "Colunas" de conhecer e reexibir as colunas secundárias ocultadas.
  - *Ocultar colunas apenas via CSS (`hidden` por breakpoint)*: rejeitado porque não reduz o número de células renderizadas por padrão nem oferece controle explícito ao usuário.

## 2. Coluna Principal Clicável e Remoção do Botão "Visualizar" (FR-003, FR-004, FR-005)

- **Decision**: Remover o botão `"Visualizar"` da coluna `Ações` de `EntityTable.jsx` e tornar a célula da coluna principal clicável via `<button type="button">` estilizado como link interativo (`text-indigo-700 hover:underline font-medium text-left`), com fallback `#{entity.id}` quando o valor estiver vazio. A coluna principal é resolvida por `getPrimaryClickColumn(visibleColumns, allColumns)` na ordem de prioridade: `name` → `title` → `titulo` → `institution_name` → `role_function` → `id` → primeira coluna visível. No seletor **"Colunas"**, a coluna principal permanece travada (não desmarcável) para impedir que uma linha fique sem ponto de abertura.
- **Rationale**: Garante acessibilidade nativa por teclado (`Enter` / `Space` em `<button>`), evita que qualquer entidade sem `name` (como `awards`, `articles`, `professional_activities`, `proficiencies`, `research_productions`) fique inacessível e mantém `Deletar`, `Vincular` e checkbox de fusão funcionando sem alterações.
- **Alternatives considered**:
  - *Tornar a linha inteira (`<tr>`) clicável*: rejeitado porque conflita com o checkbox de seleção para fusão e com os botões `Deletar` e `Vincular` na mesma linha.

## 3. Barra de Abas Interna na Área de Trabalho (FR-006..FR-011)

- **Decision**: Substituir o estado único `editingItem` em `EntityPage.jsx` e `SrcAcoesPage.jsx` por um hook compartilhado `frontend/src/hooks/useRecordTabs.js` e pelo componente `frontend/src/components/RecordTabsBar.jsx`, renderizando uma barra de abas no topo da página com a aba fixa **"Listagem"** e abas dinâmicas fecháveis para cada registro aberto (ou `"Novo Registro"`).
- **Rationale**:
  - Clicar no nome de um registro já aberto foca a aba existente (deduplicação por `recordId`), evitando abas duplicadas (`FR-009`).
  - Cada aba mantém seu próprio formulário (`key={tab.tabKey}`), seu indicador de alterações não salvas (`dirty`) e confirmação via `window.confirm` ao tentar fechar uma aba suja (`FR-011`).
  - Ao salvar um registro, o item atualizado atualiza a aba correspondente (convertendo `"Novo Registro"` em aba persistida ou fechando conforme fluxo) e recarrega os dados da listagem (`FR-010`).
  - Ao excluir um registro na tabela, `closeByRecordId(id)` fecha automaticamente qualquer aba aberta daquele registro (`FR-010`).
- **Alternatives considered**:
  - *Abrir janelas nativas do Tauri por registro*: rejeitado na clarificação (Opção A escolhida) por fragmentar o contexto e exigir sincronização complexa entre janelas.
  - *Substituir a rota via navegação de página*: rejeitado porque destruiria os filtros, a busca, a ordenação e a página atual da listagem.

## 4. Preservação do Estado da Tabela Sem Refetch (FR-008)

- **Decision**: Manter o bloco da listagem (`TableAnalyticsPanel`, `FilterBuilderBar`, `EntityTable` e paginação) montado no DOM dentro de um container com `className={activeTabKey === 'list' ? '' : 'hidden'}` enquanto uma aba de registro estiver ativa.
- **Rationale**: Preserva integralmente o estado local da listagem (busca, filtros, ordenação, página atual, seleção de colunas no popover e scroll) com custo zero de re-renderização ou nova consulta ao SQLite ao alternar de volta para **"Listagem"**.
- **Alternatives considered**:
  - *Desmontar a tabela ao trocar de aba e reidratar via estado elevado*: rejeitado por exigir elevação desnecessária de estado de `EntityTable` e `TableAnalyticsPanel` e causar recargas visuais.

## 5. Impacto Zero em Backend Rust, SQLite e IPC (FR-002, FR-013)

- **Decision**: Nenhuma alteração em `src-tauri/`, migrações SQLite, `registry.rs` ou `frontend/src/services/api.js`. Toda a mudança é puramente de apresentação e estado de navegação no frontend para **Horizon**, **Horizon Legacy** e **Ações SRC**, mantendo **Egressos** e **Egressos — Dados** intactos.
- **Rationale**: Atende estritamente ao Princípio VI da Constituição (lógica de negócio em Rust permanece intocada; nenhuma regra SQL/persistência é duplicada no JS) e garante paridade 100% nas exportações canônicas e na curadoria.
