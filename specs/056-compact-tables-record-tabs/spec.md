# Feature Specification: Tabelas Compactas, Clique Direto no Nome e Detalhes em Nova Aba

**Feature Branch**: `056-compact-tables-record-tabs`

**Created**: 2026-12-17

**Status**: Draft

**Input**: User description: "ok , temos 3 correçoes que precisamos fazer , atualmente as tableas visualmente estao muito grandes , alem disso fica estranho mexer em um individuo em uma aba , fora que seria mais facil clicar no nome para visualizar em vez de um bootao visualizar . entao o que precisamos fazer : esconder as outras partes da tableas , deixando so informaçoes basicas (exemplo , em pesquisador deixar id nome e campus ), de modo a nao precisar deslocar a tablea na direita e esquerda para ver ela toda (e so esconder os outras partes , n deletar ) , mudar para quando clicar no nome da pessoa ,aparecer tudo da pessoa (que nem quando clicar em visualizar, esse botao n existiria mais ) , e por ultimo fazer com que ao clicar , abra uma nova aba com os dados , ao inves de ser na mesma aba das tabelas"

## Clarifications

### Session 2026-12-17

- Q: Ao clicar no nome de uma pessoa ou registro na tabela, como essa "nova aba" com os dados completos deve funcionar dentro do aplicativo? (FR-006) → A: Barra de abas interna na própria tela da entidade (ex.: `[Tabela] [João Silva ×] [Maria ×]` no topo da área de trabalho, permitindo abrir múltiplos registros, alternar entre eles e fechar cada aba).
- Q: Além de exibir apenas as colunas essenciais por padrão na tabela, o usuário deve ter um botão opcional para reexibir temporariamente alguma coluna oculta, ou a tabela deve permanecer sempre fixa nas colunas compactas? (FR-001) → A: Compacta por padrão com botão discreto "Colunas" para reexibir/ocultar colunas secundárias temporariamente quando desejado.
- Q: Quais áreas do aplicativo devem receber essa mudança de tabela compacta, clique direto no nome e abertura em nova aba? (FR-013) → A: Horizon, Horizon Legacy e Ações SRC (todas as tabelas de curadoria de entidades que possuem o botão "Visualizar"); Egressos e Egressos — Dados permanecem fora do escopo.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Listagem Compacta com Informações Essenciais (Priority: P1)

Como curador ou administrador, ao abrir qualquer tela de listagem de entidades (como Pesquisadores, Estudantes, Artigos, Grupos de Pesquisa, Iniciativas, Orientações, Ações de Extensão e demais tabelas de curadoria), desejo visualizar apenas as colunas essenciais de identificação e contexto na grade principal (por exemplo, em Pesquisadores e Estudantes: **ID**, **Nome** e **Campus**), para que toda a tabela caiba confortavelmente na largura da tela sem exigir rolagem horizontal para a direita ou para a esquerda. Todas as demais informações do registro permanecem preservadas e intactas, apenas ocultas da grade resumida e disponíveis na visualização detalhada.

**Why this priority**: Elimina o principal atrito visual atual — tabelas excessivamente largas que obrigam o usuário a rolar horizontalmente para ler informações básicas ou alcançar os botões de ação.

**Independent Test**: Pode ser testada abrindo qualquer listagem de entidade em uma janela de desktop padrão (ex.: 1280px de largura) e verificando que: (1) apenas as 3 ou 4 colunas essenciais são exibidas na tabela, (2) não há necessidade de rolagem horizontal para visualizar todas as colunas visíveis e ações da linha, e (3) ao abrir um registro, todos os campos ocultados da tabela continuam presentes, completos e editáveis sem perda de dados.

**Acceptance Scenarios**:

1. **Given** que o usuário acessa a listagem de Pesquisadores ou Estudantes, **When** a tabela é exibida, **Then** a grade mostra apenas as colunas essenciais (**ID**, **Nome** e **Campus**), além da caixa de seleção e das ações da linha, ocultando colunas secundárias (como classificação, LinkedIn, vínculos de artigos, orientações, formação, áreas de conhecimento e grupos).
2. **Given** que o usuário acessa qualquer outra entidade com muitas colunas (como Iniciativas, Grupos, Orientações, Artigos, Atividades Profissionais, Proficiências ou Ações SRC), **When** a tabela é exibida, **Then** apenas as 3 a 4 colunas essenciais para identificação do registro são exibidas, permitindo leitura completa sem deslocamento horizontal da tabela.
3. **Given** um registro com campos secundários preenchidos (ocultos na tabela), **When** o usuário abre o registro ou executa busca, filtro ou exportação, **Then** todos os dados e relacionamentos continuam integralmente preservados e acessíveis.

---

### User Story 2 - Acesso aos Detalhes pelo Clique no Nome (Sem Botão "Visualizar") (Priority: P1)

Como curador, ao localizar uma pessoa ou registro na tabela, desejo clicar diretamente sobre o nome (ou título/identificador principal) na linha da tabela para abrir seus detalhes completos, sem a presença do botão redundante "Visualizar" na coluna de ações, tornando a navegação mais natural e reduzindo a largura ocupada pelas ações.

**Why this priority**: Simplifica a interação diária de curadoria, aproxima o comportamento do padrão esperado pelos usuários e libera ainda mais espaço horizontal na tabela ao remover o botão "Visualizar".

**Independent Test**: Pode ser testada inspecionando qualquer tabela de listagem e verificando que o botão "Visualizar" não existe mais na coluna de ações, que o nome/título principal de cada linha apresenta indicação visual interativa (link/realce ao passar o mouse) e que clicar nele (ou ativá-lo via teclado) abre a visualização completa do registro.

**Acceptance Scenarios**:

1. **Given** uma tabela de listagem exibindo registros, **When** o usuário observa a coluna de ações de cada linha, **Then** o botão "Visualizar" não é mais exibido, mantendo apenas as demais ações aplicáveis (como "Deletar" e "Vincular").
2. **Given** uma linha de Pesquisador, Estudante, Grupo, Organização ou outra entidade com nome ou título, **When** o usuário passa o cursor sobre o nome/título e clica nele, **Then** o sistema abre a visualização completa com todos os dados, vínculos e opções de edição daquele registro.
3. **Given** uma entidade cujo conjunto de colunas visíveis não possui nome ou título textual (ou um registro com nome vazio), **When** a tabela é exibida, **Then** o identificador principal da linha (como o ID ou rótulo descritivo principal) é clicável com o mesmo comportamento, garantindo que nenhum registro fique inacessível.

---

### User Story 3 - Abertura dos Dados do Registro em Nova Aba Dedicada (Priority: P1)

Como curador, ao clicar no nome de uma pessoa ou registro na tabela, desejo que os dados completos daquele registro sejam abertos em uma **nova aba** dentro da área de trabalho (ao lado da aba fixa da tabela), em vez de substituir ou abrir dentro da mesma tela da tabela. Dessa forma, posso consultar e editar um ou mais indivíduos em abas separadas e alternar livremente entre as abas de detalhes e a tabela original sem perder a página, os filtros ou a busca aplicada.

**Why this priority**: Resolve o desconforto de editar um indivíduo misturado na mesma tela da listagem, preserva o contexto de navegação na tabela e permite comparar ou curar múltiplos registros em paralelo.

**Independent Test**: Pode ser testada clicando no nome de um registro na tabela, verificando que uma nova aba identificada pelo nome/ID do registro aparece ao lado da aba da tabela, alternando entre a aba da tabela e a(s) aba(s) aberta(s), editando ou fechando uma aba de registro e confirmando que o estado da tabela (busca, filtros, ordenação e página atual) permanece preservado.

**Acceptance Scenarios**:

1. **Given** que o usuário está na aba de listagem da tabela (com busca, ordenação ou página selecionada), **When** clica no nome de um registro, **Then** uma nova aba dedicada é aberta com os detalhes completos do registro e passa a ficar em foco, enquanto a aba da tabela permanece intacta em segundo plano.
2. **Given** uma aba de registro aberta e a aba fixa da tabela visível, **When** o usuário clica de volta na aba da tabela e clica em um segundo registro diferente, **Then** uma segunda aba de registro é aberta ao lado das anteriores, permitindo alternar entre a tabela e múltiplos registros abertos simultaneamente.
3. **Given** que o usuário já possui uma aba aberta para um determinado registro, **When** clica novamente no nome desse mesmo registro na tabela, **Then** o sistema foca a aba já aberta em vez de criar uma aba duplicada para o mesmo registro.
4. **Given** que o usuário está visualizando a aba de um registro e conclui uma edição (salvar) ou fecha a aba pelo botão de fechar, **When** retorna à aba da tabela, **Then** a tabela reflete automaticamente as alterações salvas e mantém a paginação, busca e filtros exatamente como estavam antes; se houver alterações não salvas ao tentar fechar a aba, o sistema solicita confirmação.

---

### Edge Cases

- **Registros sem nome ou título**: Entidades que não possuem campo de nome/título (ou registros cujo nome esteja vazio/nulo) devem tornar clicável a coluna de identificação principal (ex.: ID ou rótulo descritivo) para que todos os registros possam ser abertos.
- **Nomes muito longos no título da aba**: Nomes extensos de pessoas, artigos ou iniciativas devem ser truncados com reticências no cabeçalho da aba, exibindo o nome completo em dica ao passar o cursor, evitando que a barra de abas quebre o layout.
- **Muitas abas abertas simultaneamente**: Quando o usuário abrir vários registros em sequência, a barra de abas deve acomodar a navegação horizontal entre abas sem quebrar a estrutura da página e oferecer opção prática para fechar abas individuais.
- **Exclusão de um registro com aba aberta**: Se o usuário excluir um registro diretamente pela tabela (ou de dentro da própria aba), a aba correspondente a esse registro deve ser fechada automaticamente e a listagem atualizada.
- **Fechamento com alterações não salvas**: Se o usuário modificou campos em uma aba de detalhes e tentar fechá-la sem salvar, o sistema deve confirmar se deseja descartar as alterações antes de encerrar a aba.
- **Acessibilidade por teclado**: O elemento clicável do nome/título na tabela e os controles de seleção/fechamento das abas devem ser navegáveis e acionáveis via teclado.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema DEVE exibir **por padrão** em todas as tabelas de listagem de entidades apenas um conjunto compacto de colunas essenciais para identificação e contexto imediato (ex.: **ID**, **Nome** e **Campus** para Pesquisadores e Estudantes; no máximo 3 a 4 colunas informativas para as demais entidades), de modo que a tabela caiba na largura útil de desktop padrão sem necessidade de rolagem horizontal, oferecendo ainda um controle discreto **"Colunas"** para que o usuário possa reexibir/ocultar colunas secundárias temporariamente e restaurar o padrão compacto quando desejar.
- **FR-002**: O sistema NÃO DEVE excluir, alterar ou truncar no armazenamento quaisquer atributos ou vínculos das entidades ao ocultá-los da tabela compacta; todos os campos ocultados DEVEM continuar integralmente disponíveis para visualização e edição na tela de detalhes, bem como preservados em buscas, filtros, ordenações e exportações.
- **FR-003**: O sistema DEVE remover o botão "Visualizar" da coluna de ações de todas as tabelas de listagem de entidades.
- **FR-004**: O sistema DEVE tornar o campo identificador principal exibido na linha da tabela (prioritariamente **Nome** ou **Título**, com fallback para o identificador principal da entidade quando não houver nome/título ou quando estiver vazio) um elemento interativo clicável com realce visual claro de que pode ser acionado.
- **FR-005**: Ao acionar o nome/identificador principal de um registro na tabela, o sistema DEVE abrir a visualização completa do registro com todos os seus dados, relacionamentos e ações de edição (equivalente ao que antes era exibido ao clicar em "Visualizar").
- **FR-006**: O sistema DEVE abrir os detalhes do registro acionado em uma **nova aba** dedicada em uma barra de abas interna no topo da área de trabalho da entidade, mantendo a aba principal da tabela ("Listagem" / tabela de registros) fixa e permitindo abrir, alternar e fechar abas individuais de registros.
- **FR-007**: Cada aba de registro aberta DEVE exibir um título descritivo identificando o registro (ex.: nome/título resumido ou ID quando ausente) e um controle explícito para fechar a aba.
- **FR-008**: O sistema DEVE permitir que múltiplas abas de registros permaneçam abertas simultaneamente, permitindo alternar entre a aba da tabela e qualquer aba de registro aberta sem recarregar nem perder o estado da tabela (termo de busca, filtros ativos, ordenação e página atual).
- **FR-009**: Se o usuário clicar novamente em um registro que já possui uma aba aberta na mesma sessão de listagem, o sistema DEVE ativar e focar a aba existente em vez de abrir uma aba duplicada.
- **FR-010**: Alterações salvas em uma aba de registro DEVEM atualizar imediatamente os dados exibidos tanto na aba do registro quanto na tabela da aba de listagem; caso um registro seja excluído, sua aba aberta (se houver) DEVE ser fechada automaticamente.
- **FR-011**: Ao tentar fechar uma aba de registro que possua alterações não salvas no formulário de edição, o sistema DEVE solicitar confirmação ao usuário antes de descartar os dados digitados.
- **FR-012**: As demais ações da linha na tabela (como seleção múltipla para fusão, "Deletar" e "Vincular", quando aplicáveis) DEVEM continuar funcionando normalmente após a remoção do botão "Visualizar" e a compactação das colunas.
- **FR-013**: A compactação de colunas, o clique direto no nome e a abertura em nova aba DEVEM ser aplicados de forma consistente nas áreas de curadoria que utilizam a listagem tabular de entidades (**Horizon**, **Horizon Legacy** e **Ações SRC**); as áreas **Egressos** e **Egressos — Dados** permanecem fora do escopo desta entrega.

### Key Entities

- **Listagem Compacta de Entidade**: Visão tabular resumida exibida na aba fixa de listagem, contendo apenas as colunas essenciais de identificação e contexto, seleção para fusão e ações de linha sem o botão "Visualizar".
- **Registro Completo**: Conjunto integral de atributos, metadados e relacionamentos de uma entidade, preservado sem perdas mesmo quando a maioria de suas colunas está oculta na listagem compacta.
- **Aba de Registro**: Aba dinâmica aberta na barra de abas da tela de trabalho quando um registro é clicado, vinculada ao identificador único do registro e capaz de hospedar sua visualização e edição completa de forma isolada da tabela.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das tabelas de listagem de entidades passam a ser exibidas sem necessidade de rolagem horizontal em telas de desktop padrão (1280px ou mais de largura).
- **SC-002**: Na visualização padrão, 100% das tabelas de listagem exibem no máximo 4 colunas informativas de dados (ex.: ID, Nome e Campus em Pesquisadores e Estudantes), mantendo 0 perda de dados nos detalhes do registro, na seleção opcional de colunas e nas exportações.
- **SC-003**: O botão "Visualizar" é removido de 100% das linhas das tabelas de listagem, reduzindo o número de cliques necessários para abrir um registro a partir do nome para exatamente 1 clique direto no nome/título.
- **SC-004**: 100% das aberturas de registro a partir da tabela passam a ocorrer em uma nova aba dedicada ao lado da aba da tabela, preservando 100% do estado da listagem (busca, filtros, ordenação e página) ao alternar de volta para a tabela.
- **SC-005**: Usuários conseguem abrir, alternar e fechar múltiplos registros em paralelo sem duplicação de abas para o mesmo registro e com atualização automática da listagem após qualquer edição salva.

## Assumptions

- As "novas abas" solicitadas referem-se a uma barra de abas dentro da própria interface de trabalho da entidade (ao lado da aba principal da tabela), permitindo alternar rapidamente entre a tabela e os registros abertos dentro do aplicativo desktop sem abrir novas janelas externas do sistema operacional.
- O conjunto de colunas visíveis de cada entidade será ajustado priorizando identificação (ID), rótulo principal (Nome/Título) e contexto primário (como Campus, Ano ou Instituição, conforme a entidade), mantendo os campos restantes exclusivamente ocultos da grade.
- Todas as regras de negócio, permissões de edição/somente-leitura, curadoria de operações e exportações canônicas existentes permanecem inalteradas.
