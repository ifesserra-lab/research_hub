# Feature Specification: Suporte Multi-Provedor de IA no Chatbot e 6ª Aba de Assistente Analítico Global com Cruzamento de Dados

**Feature Branch**: `043-multi-ai-cross-tab`

**Created**: 2026-11-23

**Status**: Draft

**Input**: User description: "proxima features sao as seguintes , agora alem do gemini , o bot de ia deve aceitar outros programas como chatgpt , opencode , claude , mistrarl , etc , o maximo possivel . alem disso uma nova aba sera criada alem das 5 abas das tabelas , nela teria outro chatbot que seria usado para tirar duvidas e criar graficos de TODAS as outras abas , alem pe poder cruzar os dados das diferentes abas para gerar suas respostas e graficos"

## Clarifications

### Session 2026-11-23

- Q: Como o aplicativo deve se conectar ao OpenCode como provedor de IA? (FR-001) → A: Apenas **OpenCode Zen** (nuvem via chave de API), mantendo o modo Provedor Personalizado para qualquer conexão local adicional.
- Q: Quando o usuário alterna o provedor ou modelo de IA ativo no seletor do chatbot, essa escolha deve valer globalmente para todas as abas ou ser independente por aba? (FR-005) → A: **Global para todo o aplicativo** — um único provedor/modelo ativo compartilhado entre as 5 abas de dados e a 6ª aba global.
- Q: Como deve ser organizada a interface da nova 6ª aba (Assistente Analítico Global) para exibir o chatbot, o seletor das 5 bases e os gráficos fixados? (FR-006, FR-011) → A: **Duas sub-visões internas** seguindo o padrão das demais abas: **"💬 Chat Global"** (conversa em largura total + status e seletor das 5 abas no topo) e **"📊 Gráficos Fixados"** (galeria dedicada dos gráficos cruzados e individuais salvos).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Configuração e Troca de Múltiplos Provedores de IA (Priority: P1)

O curador deseja conectar o Assistente de IA do aplicativo ao serviço de inteligência artificial de sua preferência — não ficando mais restrito apenas ao **Google Gemini**. Pelo diálogo de configuração de IA, o usuário pode cadastrar, testar, selecionar e remover credenciais para os principais provedores do mercado (**Google Gemini**, **OpenAI / ChatGPT**, **Anthropic Claude**, **Mistral AI**, **OpenCode Zen**, **Groq**, **DeepSeek**, **OpenRouter**, **xAI / Grok**, **Perplexity**), além de conectar **modelos locais** (como **Ollama** ou **LM Studio**) e **qualquer outro provedor personalizado** compatível com o padrão aberto de conversação por IA, informando o endereço do serviço, o modelo desejado e (quando aplicável) a chave de acesso.

**Why this priority**: É a fundação da primeira parte da solicitação do usuário. Sem a camada multi-provedor e o gerenciamento seguro de credenciais por provedor, o chatbot continua preso a um único fornecedor.

**Independent Test**: Pode ser testado de forma independente abrindo o diálogo de configuração de IA, cadastrando chaves para dois ou mais provedores (por exemplo, Gemini e ChatGPT ou Claude), testando a conexão de cada um, alternando o provedor ativo no cabeçalho do chat e enviando uma pergunta em qualquer aba para confirmar que o provedor selecionado responde normalmente.

**Acceptance Scenarios**:

1. **Given** que o usuário já possuía uma chave do Google Gemini configurada anteriormente, **When** abre o novo diálogo de configuração de IA, **Then** sua chave do Gemini continua preservada e funcional sem necessidade de recadastro, enquanto os novos provedores aparecem disponíveis para configuração.
2. **Given** o diálogo de configuração de IA aberto, **When** o usuário escolhe um provedor (como ChatGPT/OpenAI, Claude, Mistral, OpenCode, Groq, DeepSeek, OpenRouter, xAI ou Perplexity), informa sua chave de acesso, escolhe o modelo e clica em salvar, **Then** o sistema armazena a credencial localmente com proteção restrita ao usuário do sistema operacional, exibe apenas uma dica mascarada dos últimos 4 caracteres e nunca reexibe a chave completa.
3. **Given** um provedor configurado (em nuvem ou local/personalizado), **When** o usuário clica em "Testar Conexão", **Then** o sistema valida a comunicação com o provedor selecionado e informa se está pronto para uso (com o modelo ativo) ou apresenta uma mensagem clara explicando o motivo da falha (chave inválida, saldo/cota esgotada, modelo indisponível ou serviço local fora do ar).
4. **Given** dois ou mais provedores configurados, **When** o usuário alterna o provedor ou modelo ativo pelo seletor rápido no cabeçalho do chatbot, **Then** as próximas perguntas enviadas passam a ser respondidas imediatamente pelo novo provedor selecionado, sem perder o histórico da conversa.
5. **Given** um usuário que deseja utilizar um provedor não listado nos predefinidos ou um modelo rodando localmente na própria máquina, **When** seleciona a opção de provedor local ou personalizado, informa o endereço do serviço, o nome do modelo e (opcionalmente) a chave de acesso, **Then** consegue testar e utilizar esse provedor no chatbot exatamente como os provedores predefinidos.

---

### User Story 2 - 6ª Aba Dedicada: Assistente Analítico Global com Visão de Todas as 5 Abas (Priority: P1)

O curador acessa uma **nova 6ª aba** no topo do aplicativo (ao lado das 5 abas de dados: **Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**), dedicada exclusivamente a um **Chatbot Analítico Global**. Nessa aba, o usuário visualiza rapidamente quais das 5 bases locais estão carregadas (com seus respectivos totais de registros), pode selecionar se quer consultar **todas as 5 abas ao mesmo tempo** ou um subconjunto específico delas, e faz perguntas em linguagem natural abrangendo qualquer uma das abas sem precisar alternar entre elas (por exemplo: *"Faça um resumo geral de quantos registros temos em cada uma das 5 bases"*, *"Compare o volume de projetos no Horizon com as ações de extensão no SRC"* ou *"Quais cursos aparecem nos Egressos e quantos grupos de pesquisa existem no Horizon?"*).

**Why this priority**: Entrega o novo espaço central de análise multi-base solicitado pelo usuário, unificando a consulta de todo o ecossistema de dados do aplicativo em uma única conversa.

**Independent Test**: Pode ser testado abrindo a 6ª aba com dados carregados em duas ou mais das 5 abas, verificando o painel de status das bases disponíveis, enviando perguntas que mencionem dados de diferentes abas e confirmando que as respostas trazem os números reais de cada base consultada.

**Acceptance Scenarios**:

1. **Given** o aplicativo aberto na tela principal, **When** o usuário observa a barra de navegação de abas, **Then** encontra a nova 6ª aba dedicada ao Assistente Global ao lado das 5 abas existentes (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**).
2. **Given** que o usuário acessa a 6ª aba, **When** a interface carrega, **Then** o sistema exibe indicadores claros mostrando quais das 5 bases possuem dados carregados e quais estão vazias, além de um seletor de escopo (padrão: **Todas as abas carregadas**) e sugestões rápidas de perguntas multi-aba.
3. **Given** dados carregados em múltiplas abas e pelo menos um provedor de IA configurado, **When** o usuário faz uma pergunta abrangendo informações de duas ou mais abas diferentes, **Then** o assistente combina o contexto analítico real de todas as abas selecionadas e responde de forma clara, citando explicitamente de qual aba veio cada número.
4. **Given** que o usuário restringe o seletor de escopo da 6ª aba para apenas duas abas (por exemplo, **Horizon** e **Egressos**), **When** envia uma pergunta, **Then** o assistente concentra sua análise apenas nas abas marcadas.

---

### User Story 3 - Cruzamento de Dados entre Abas e Geração de Gráficos Unificados (Priority: P1)

Na 6ª aba (Assistente Analítico Global), o curador solicita perguntas e gráficos que **cruzam dados entre diferentes abas** — por exemplo: *"Gere um gráfico comparando a quantidade de registros por campus entre Horizon e SRC"*, *"Cruze os cursos dos Egressos com os grupos de pesquisa do Horizon e mostre um gráfico comparativo"*, *"Mostre a evolução anual combinada de projetos no Horizon e ações no SRC"* ou *"Crie um gráfico dos 10 campi mais ativos somando Horizon, Horizon Legacy e SRC"*. O sistema realiza o cruzamento localmente sobre os dados reais das bases envolvidas (por dimensões comuns como campus, curso, ano, área ou pesquisador/participante, respeitando privacidade), gera a resposta fundamentada e renderiza gráficos comparativos ou unificados diretamente na conversa, com opções para **baixar como imagem (PNG)** e **fixar no Painel de Gráficos da 6ª aba**.

**Why this priority**: É o diferencial analítico mais valioso da 6ª aba — transformar bases isoladas em visões comparativas e cruzadas prontas para relatórios institucionais.

**Independent Test**: Pode ser testado na 6ª aba solicitando um gráfico comparativo entre duas abas carregadas (por exemplo, distribuição por campus ou por ano entre Horizon e SRC), verificando que os valores do gráfico correspondem exatamente aos registros locais de cada aba, que é possível baixar o gráfico em imagem PNG de alta resolução e fixá-lo no painel da 6ª aba.

**Acceptance Scenarios**:

1. **Given** duas ou mais abas com dados carregados que compartilham uma dimensão comparável (como campus, curso, ano ou categoria), **When** o usuário pede ao chatbot da 6ª aba para cruzar esses dados e gerar um gráfico, **Then** o sistema calcula o cruzamento sobre os dados locais reais e exibe na conversa um gráfico estruturado (barras horizontais, colunas, rosca ou barras comparativas multi-série) com legenda identificando cada aba de origem.
2. **Given** uma solicitação na 6ª aba por um gráfico de uma única aba específica (por exemplo, *"Gere um gráfico de bolsas do Horizon"*), **When** o chatbot responde, **Then** o gráfico é gerado normalmente a partir dos dados daquela aba e exibido na conversa com as ações **"🖼️ Baixar Imagem (PNG)"** e **"📌 Fixar Gráfico"**.
3. **Given** um gráfico cruzado ou individual gerado na 6ª aba, **When** o usuário clica em **"📌 Fixar Gráfico"**, **Then** o gráfico passa a ficar salvo e visível no painel de gráficos fixados da 6ª aba (persistido entre sessões), podendo ser exportado em PNG ou removido quando desejado.
4. **Given** uma solicitação de cruzamento envolvendo abas com dados pessoais sensíveis (**SRC** ou **Egressos — Dados**), **When** o sistema processa o cruzamento e consulta um provedor de IA externo, **Then** toda a correspondência entre registros ocorre localmente na máquina do usuário e apenas contagens agregadas, categorias e rótulos não identificáveis são enviados ao provedor de IA, nunca expondo CPFs, e-mails pessoais ou identificadores individuais sensíveis.

---

### User Story 4 - Consistência Multi-Provedor nas 5 Abas Existentes e Persistência Isolada (Priority: P2)

O curador continua utilizando o Assistente de IA dentro de cada uma das 5 abas individuais (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**), agora aproveitando qualquer um dos provedores de IA configurados. O histórico de conversas da 6ª aba permanece salvo localmente de forma independente dos históricos das 5 abas, e nenhum dado de configuração de provedores, históricos de chat ou gráficos fixados interfere nos arquivos exportados das bases canônicas.

**Why this priority**: Garante que a evolução multi-provedor beneficie imediatamente todo o aplicativo (todas as 5 abas + a 6ª aba) mantendo total compatibilidade e integridade dos dados exportados.

**Independent Test**: Pode ser testado trocando o provedor ativo para um provedor não-Gemini (como Claude ou OpenAI), fazendo uma pergunta em uma das 5 abas individuais e outra na 6ª aba, fechando e reabrindo o aplicativo e confirmando que ambos os históricos foram preservados separadamente e que a exportação das bases permanece inalterada.

**Acceptance Scenarios**:

1. **Given** qualquer provedor de IA configurado como ativo, **When** o usuário utiliza o Assistente IA em qualquer uma das 5 abas individuais ou na 6ª aba global, **Then** o provedor ativo é usado de forma transparente para responder perguntas e gerar gráficos.
2. **Given** conversas ativas na 6ª aba e nas 5 abas individuais, **When** o usuário clica em "Limpar Conversa" na 6ª aba, **Then** apenas o histórico da 6ª aba é limpo, preservando intactas as conversas das outras 5 abas e os gráficos fixados.
3. **Given** múltiplos provedores configurados, conversas na 6ª aba e gráficos cruzados fixados, **When** o usuário exporta os dados de qualquer uma das 5 abas, **Then** os pacotes exportados mantêm exatamente o formato canônico original, sem nenhum vestígio de credenciais, históricos ou gráficos do assistente.

---

### Edge Cases

- **Nenhum provedor de IA configurado**: Se o usuário tentar enviar uma mensagem em qualquer aba (incluindo a 6ª aba) sem nenhum provedor configurado, o sistema exibe um aviso amigável com botão direto para abrir o diálogo **"Configurar Provedores de IA"** sem perder o texto digitado.
- **Apenas parte das 5 abas possui dados carregados**: Se apenas 1, 2 ou 3 das 5 abas tiverem dados importados, a 6ª aba funciona normalmente com as bases disponíveis, informa claramente quais abas estão vazias e orienta o usuário caso pergunte sobre uma aba ainda sem dados.
- **Nenhuma das 5 abas possui dados carregados**: A 6ª aba informa que todas as bases locais estão vazias, sugere importar ou sincronizar ao menos uma aba, e ainda permite responder dúvidas gerais sobre a estrutura do sistema.
- **Cruzamento sem dimensão comum ou sem correspondências**: Se o usuário pedir um cruzamento entre duas tabelas/abas que não possuem registros em comum ou cuja dimensão solicitada não existe em uma das abas, o assistente explica claramente a limitação encontrada nos dados reais em vez de inventar valores.
- **Provedor selecionado sem suporte nativo a geração de imagens ilustrativas**: Quando o usuário solicita uma imagem de gráfico ou infográfico usando um provedor que só gera texto, o sistema continua entregando a imagem em PNG de alta resolução renderizada localmente com os dados exatos; se o usuário pedir uma ilustração artística pura em um provedor sem modelo de imagem, o sistema informa claramente que o provedor atual não suporta geração de imagens ilustrativas e sugere alternar para um provedor compatível (como Gemini ou OpenAI).
- **Falha de rede, limite de cota ou modelo local desligado**: O sistema captura falhas de conexão, erros de autenticação, limites de taxa/cota ou serviço local inacessível e exibe mensagem clara em português indicando o provedor afetado e a ação recomendada (verificar chave, trocar de provedor ou iniciar o serviço local), preservando a mensagem do usuário e o histórico.
- **Troca ou remoção do provedor ativo**: Se o usuário remover a credencial do provedor que estava ativo, o sistema promove automaticamente outro provedor já configurado (se existir) ou altera o estado para "Nenhum provedor ativo" com aviso claro.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema DEVE suportar múltiplos provedores de IA no chatbot, oferecendo suporte predefinido para **Google Gemini**, **OpenAI (ChatGPT)**, **Anthropic (Claude)**, **Mistral AI**, **OpenCode Zen** (nuvem via chave de API), **Groq**, **DeepSeek**, **OpenRouter**, **xAI (Grok)**, **Perplexity** e **provedores locais** (como **Ollama** e **LM Studio**).
- **FR-002**: Além dos provedores predefinidos, o sistema DEVE oferecer um modo **Provedor Personalizado** que permita conectar praticamente qualquer outro programa ou serviço de IA compatível com o padrão aberto de conversação por modelos de linguagem, mediante configuração de nome, endereço do serviço, modelo desejado e credencial opcional.
- **FR-003**: O sistema DEVE permitir cadastrar, consultar status (apenas dica mascarada dos últimos 4 caracteres), testar conectividade, selecionar o modelo e remover credenciais de forma independente para cada provedor, preservando automaticamente qualquer chave do Google Gemini previamente configurada.
- **FR-004**: Nenhuma chave ou credencial de provedor de IA DEVE ser exibida novamente na interface após salva, nem gravada em logs, mensagens de erro ou arquivos exportados; todas as credenciais DEVEM ser armazenadas localmente com permissão de acesso restrita ao usuário do sistema operacional.
- **FR-005**: O usuário DEVE poder alternar rapidamente o provedor e o modelo de IA ativo diretamente a partir do cabeçalho do chatbot (tanto nas 5 abas individuais quanto na 6ª aba) e pelo diálogo de configuração de IA; essa seleção é **global para todo o aplicativo** e passa a valer imediatamente em todas as abas.
- **FR-006**: O sistema DEVE adicionar uma **6ª aba de nível superior** na navegação principal (ao lado de **Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**) dedicada ao **Assistente Analítico Global**, organizada em duas sub-visões internas no padrão visual das demais abas: **"💬 Chat Global"** (conversa em largura total com status e seletor das 5 abas no topo) e **"📊 Gráficos Fixados"** (galeria dedicada aos gráficos cruzados e individuais salvos).
- **FR-007**: A 6ª aba DEVE exibir o status atualizado de carregamento de todas as 5 bases de dados (indicando quais possuem registros e quantos registros cada uma contém) e permitir que o usuário escolha consultar **todas as abas disponíveis** ou selecionar um **subconjunto específico** de abas para a conversa.
- **FR-008**: Ao receber uma pergunta na 6ª aba, o núcleo da aplicação DEVE reunir automaticamente o contexto analítico consolidado de todas as abas selecionadas (incluindo totais por tabela, indicadores principais, esquemas disponíveis e agregações relevantes) para fundamentar a resposta exclusivamente nos dados reais carregados.
- **FR-009**: O sistema DEVE suportar **cruzamento de dados entre diferentes abas** na 6ª aba — calculando comparações, somas, distribuições paralelas e interseções por dimensões compartilhadas (como campus, curso, ano, área/categoria ou vínculos institucionais) localmente sobre os registros reais das bases envolvidas.
- **FR-010**: Na 6ª aba, o chatbot DEVE gerar tanto gráficos de uma aba específica quanto **gráficos cruzados entre múltiplas abas** (barras horizontais, colunas, rosca/proporção e gráficos comparativos multi-série com identificação clara de cada aba de origem), exibidos diretamente na conversa.
- **FR-011**: Todo gráfico gerado na 6ª aba DEVE oferecer as ações **"🖼️ Baixar Imagem (PNG)"** (renderizada em alta resolução com título, subtítulo, valores exatos e legenda) e **"📌 Fixar Gráfico"** (salvando o gráfico na sub-visão persistente **"📊 Gráficos Fixados"** da 6ª aba, com opção de visualizar, baixar novamente em PNG ou remover).
- **FR-012**: O sistema DEVE manter rigorosa proteção de dados pessoais sensíveis (como CPF, e-mail pessoal e campos sensíveis de **SRC** e **Egressos — Dados**) em todos os provedores de IA e em todos os cruzamentos entre abas: o cruzamento é computado localmente e apenas estatísticas agregadas, contagens e rótulos anonimizados são enviados a provedores externos.
- **FR-013**: A 6ª aba DEVE persistir localmente seu próprio histórico de conversa e seus gráficos fixados de maneira isolada das 5 abas de dados, permitindo limpar a conversa sem afetar os gráficos fixados nem os históricos das outras 5 abas.
- **FR-014**: Todos os provedores de IA configurados DEVEM funcionar de forma uniforme tanto na nova 6ª aba quanto nos assistentes já existentes nas 5 abas individuais, preservando o Modo Híbrido de geração de imagens (PNG de alta resolução dos gráficos locais para 100% dos provedores + geração de imagem ilustrativa nativa nos provedores que suportam esse recurso).
- **FR-015**: As credenciais de múltiplos provedores, a 6ª aba, seus históricos de conversa e seus gráficos cruzados fixados NÃO devem alterar o formato nem o conteúdo dos pacotes canônicos exportados por nenhuma das 5 abas.

### Key Entities

- **AIProviderProfile**: Configuração individual de um provedor de IA (identificador do provedor, nome de exibição, status de configuração, dica mascarada da credencial, endereço base opcional para provedores locais/personalizados, modelo selecionado e indicação de suporte a geração nativa de imagens).
- **ActiveAISelection**: Preferência ativa global do aplicativo indicando qual provedor e qual modelo estão selecionados para responder às solicitações do chatbot em todas as 6 abas.
- **CrossTabScope**: Seleção de quais das 5 abas de dados (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos**, **Egressos — Dados**) participam do contexto e dos cruzamentos de uma consulta na 6ª aba, acompanhada do estado de carregamento de cada base.
- **CrossTabChartSpec**: Especificação de gráfico gerado na 6ª aba, podendo representar uma única aba ou múltiplas séries cruzadas entre abas (título, subtítulo, tipo de visualização, abas de origem, dimensão de cruzamento, séries/valores calculados localmente e carimbo de criação).
- **GlobalChatMessage**: Mensagem persistida localmente pertencente exclusivamente à 6ª aba, contendo papel (usuário ou assistente), conteúdo textual, abas consultadas, provedor/modelo utilizado, gráficos gerados (individuais ou cruzados), imagem opcional e carimbo de tempo.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: O curador consegue configurar, testar e ativar qualquer um dos provedores predefinidos (incluindo Gemini, ChatGPT, Claude, Mistral e OpenCode) ou um provedor local/personalizado em menos de 45 segundos, com 0% de exposição de credenciais completas na interface, logs ou exportações.
- **SC-002**: 100% das chaves do Google Gemini previamente salvas continuam funcionando sem interrupção após a atualização para múltiplos provedores.
- **SC-003**: O usuário consegue alternar entre diferentes provedores de IA configurados em no máximo 2 cliques diretamente no chatbot, mantendo 100% do histórico de conversa intacto.
- **SC-004**: A 6ª aba está acessível diretamente na barra principal de abas e consegue responder perguntas combinando dados reais de até todas as 5 abas carregadas, citando corretamente a origem de cada informação.
- **SC-005**: Em 100% das solicitações válidas de gráficos individuais ou cruzados entre abas na 6ª aba, o gráfico é renderizado na conversa com os números exatos das bases locais e oferece download funcional em imagem PNG de alta resolução e fixação persistente no painel da 6ª aba.
- **SC-006**: 0 dados pessoais sensíveis (como CPFs, e-mails pessoais ou registros individuais sensíveis de SRC e Egressos — Dados) são transmitidos a provedores de IA externos durante consultas ou cruzamentos entre abas.
- **SC-007**: 100% dos pacotes canônicos exportados pelas 5 abas permanecem idênticos ao formato esperado após o uso da 6ª aba e da configuração multi-provedor.

## Assumptions

- O usuário possui credenciais válidas para os provedores em nuvem que desejar utilizar (ou um serviço de IA local instalado e em execução, como Ollama/LM Studio, para uso sem internet ou sem custo de nuvem).
- Todas as funcionalidades de curadoria, visualização, edição, importação e exportação das 5 abas continuam funcionando integralmente sem conexão à internet; quando o usuário configurar um provedor local (como Ollama ou LM Studio), até mesmo o chatbot poderá operar localmente sem acesso à internet.
- O cruzamento de dados entre abas na 6ª aba utiliza as dimensões estruturais disponíveis nas bases carregadas (como campus, curso, ano, modalidade/categoria, grupo/projeto e agregações de vínculos), realizando correspondência normalizada localmente (ignorando diferenças de maiúsculas/minúsculas e acentuação) para maximizar a precisão das comparações entre bases heterogêneas.
- Caso um provedor escolhido não possua suporte nativo a geração de imagens ilustrativas, a geração de gráficos e infográficos em imagem PNG de alta resolução continua 100% funcional por meio da renderização local fiel aos dados.
