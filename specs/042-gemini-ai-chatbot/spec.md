# Feature Specification: Agente de IA Chatbot (Gemini) com Respostas Contextualizadas, Geração de Gráficos e Imagens nas 5 Abas

**Feature Branch**: `042-gemini-ai-chatbot`

**Created**: 2026-11-17

**Status**: Draft

**Input**: User description: "a proxima feature a a inclusao de um agente de IA chatbot no dashboard , ou em uma pagina separada dentro das abas, pra responder perguntas e gerar graficos e img com as informações solicitadas ao chatbot , a ia seria gemini , e o token da ia seria colocado do mesmo modo que e colocado o github token  , vale para as 5 abas"

## Clarifications

### Session 2026-11-17

- Q: Onde o Assistente de IA Chatbot (Gemini) deve ficar posicionado dentro de cada uma das 5 abas (Horizon, Horizon Legacy, SRC, Egressos e Egressos — Dados)? (FR-003) → A: Em ambos os lugares: uma página dedicada "🤖 Assistente IA" no menu de navegação de cada uma das 5 abas e também um painel expansível integrado diretamente no Dashboard Geral de cada aba, compartilhando a mesma conversa da aba.
- Q: Como deve funcionar a geração de imagens (`img`) e gráficos quando solicitada ao Chatbot Gemini? (FR-006, FR-007) → A: Modo Híbrido (Infográfico/Gráfico em PNG de alta resolução com os números exatos da base local + geração de imagens via API Gemini quando solicitado), sempre com botões para "🖼️ Baixar Imagem (PNG)" e "📌 Fixar no Dashboard".
- Q: O histórico de conversas do Chatbot (mensagens, gráficos e imagens geradas em cada uma das 5 abas) deve ficar salvo no banco de dados local SQLite entre sessões do aplicativo ou apenas em memória durante a sessão aberta? (FR-009) → A: Persistido no SQLite local por aba (`scope`) até que o usuário clique em "Limpar Conversa", permitindo alternar entre o Dashboard e a página dedicada "🤖 Assistente IA" ou reabrir o aplicativo sem perder o histórico, sem afetar os arquivos exportados.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Configuração Segura do Token da IA Gemini (Priority: P1)

O curador deseja configurar, testar e gerenciar sua chave de API do **Google Gemini** exatamente da mesma forma que gerencia o Token do GitHub: por meio de um diálogo dedicado acessível nas 5 abas, armazenando a chave localmente com permissão restrita no sistema operacional, exibindo apenas os últimos 4 caracteres como dica (`token_hint`) e permitindo testar a conectividade ou remover a chave a qualquer momento.

**Why this priority**: Sem o gerenciamento seguro da chave do Gemini, o agente de IA não pode autenticar requisições ao modelo. Reutilizar o mesmo padrão de UX e segurança do Token do GitHub garante familiaridade imediata ao usuário e conformidade com as regras de segurança local do aplicativo.

**Independent Test**: Pode ser testado independentemente abrindo o diálogo "Configurar Token Gemini", salvando uma chave, verificando que apenas os 4 últimos caracteres são retornados pela interface, testando a validação da chave e removendo-a.

**Acceptance Scenarios**:

1. **Given** que nenhum token Gemini está salvo localmente, **When** o usuário abre o modal de configuração da IA em qualquer uma das 5 abas e insere uma chave válida do Gemini, **Then** o sistema persiste a chave em armazenamento local restrito (permissão `0600`), exibe o status "Token configurado" com a dica mascarada (`••••abcd`) e nunca reexibe o token completo.
2. **Given** um token Gemini configurado, **When** o usuário clica em "Testar Token Gemini", **Then** o sistema valida a chave junto ao serviço Gemini e informa se o token é válido e qual modelo está disponível, ou apresenta mensagem clara caso a chave seja inválida ou sem cota.
3. **Given** um token Gemini configurado, **When** o usuário clica em "Remover Token", **Then** a chave é apagada imediatamente do armazenamento local e o status passa a "Não configurado".

---

### User Story 2 - Chatbot Analítico Contextualizado nas 5 Abas (Priority: P1)

O curador acessa qualquer uma das 5 abas do sistema (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**) — seja diretamente pelo painel do Assistente de IA no Dashboard ou pela página dedicada **Assistente IA** no menu da aba — e faz perguntas em linguagem natural sobre os dados daquela aba (por exemplo: *"Quantos projetos ativos existem no campus Serra e quais são os 5 grupos com mais iniciativas?"*, *"Quais são as principais ações de extensão do SRC?"* ou *"Qual é o perfil de empregabilidade e principais empresas dos egressos de BSI?"*). O agente analisa o contexto real da base local daquela aba e responde de forma clara, precisa e fundamentada nos registros carregados.

**Why this priority**: Permite ao curador extrair insights complexos, resumos executivos e contagens cruzadas em segundos usando linguagem natural sobre qualquer uma das 5 bases locais.

**Independent Test**: Pode ser testado selecionando qualquer uma das 5 abas com dados carregados, enviando uma pergunta ao Chatbot e verificando que a resposta textual utiliza os indicadores, tabelas e contagens reais daquela aba específica, mantendo histórico da conversa.

**Acceptance Scenarios**:

1. **Given** uma das 5 abas com dados carregados e o token Gemini configurado, **When** o usuário envia uma pergunta sobre métricas, entidades ou cruzamentos da aba atual, **Then** o sistema coleta o resumo analítico e amostras/agregações relevantes da base local daquela aba, consulta o Gemini e exibe a resposta formatada no chat.
2. **Given** que o usuário alterna entre abas diferentes (ex.: de **Horizon** para **SRC** ou **Egressos**), **When** faz uma pergunta no Assistente IA, **Then** o agente responde estritamente com base nos dados e tabelas pertencentes à aba ativa, mantendo históricos de conversa isolados por aba.
3. **Given** que o usuário está no Dashboard Geral ou navega pelo menu lateral de qualquer uma das 5 abas, **When** clica em "Assistente IA (Gemini)", **Then** pode interagir com o chatbot com sugestões rápidas de perguntas adaptadas ao domínio da aba atual.

---

### User Story 3 - Geração de Gráficos e Imagens sob Demanda pelo Chatbot (Priority: P1)

Durante a conversa com o chatbot em qualquer uma das 5 abas, o curador solicita a criação de gráficos ou imagens visuais com as informações desejadas (ex.: *"Gere um gráfico de barras com os 10 campi com mais projetos ativos"*, *"Crie um gráfico de rosca da distribuição de bolsas por programa e gere uma imagem para meu relatório"*). O chatbot retorna na própria mensagem o gráfico renderizado a partir dos dados locais e/ou a imagem gerada, permitindo ao usuário **baixar a imagem (PNG)** para usar em relatórios/apresentações ou **fixar o gráfico diretamente no Dashboard da aba**.

**Why this priority**: Transforma o chatbot em uma ferramenta ativa de produção visual: além de responder perguntas, ele entrega gráficos prontos e imagens exportáveis com as informações solicitadas.

**Independent Test**: Pode ser testado pedindo ao chatbot um gráfico ou imagem sobre os dados da aba ativa, verificando que o gráfico e/ou imagem é renderizado dentro da resposta do chat, que o botão "Baixar Imagem (PNG)" salva o arquivo visual e que o botão "Fixar no Dashboard" adiciona o gráfico ao Dashboard da aba.

**Acceptance Scenarios**:

1. **Given** uma solicitação do usuário pedindo um gráfico ou visualização sobre os dados da aba, **When** o chatbot processa a resposta, **Then** a resposta inclui uma especificação estruturada de gráfico calculada sobre os dados reais da aba (barras horizontais, rosca/proporção ou colunas), renderizada visualmente dentro da conversa.
2. **Given** um gráfico ou card visual gerado pelo chatbot na conversa, **When** o usuário solicita uma imagem ou clica em **"🖼️ Baixar como Imagem (PNG)"**, **Then** o sistema gera uma imagem de alta resolução contendo o título, subtítulo, gráfico/infográfico e legenda das informações solicitadas (ou imagem ilustrativa gerada pelo modelo quando aplicável) e permite salvá-la localmente.
3. **Given** um gráfico gerado pelo chatbot a partir dos dados de uma tabela da aba ativa, **When** o usuário clica em **"📌 Fixar no Dashboard"**, **Then** o gráfico é persistido nos gráficos personalizados daquela aba e passa a aparecer imediatamente no Dashboard Geral e no painel da tabela correspondente.

---

### Edge Cases

- **Token Gemini ausente ou inválido**: Se o usuário tentar enviar uma mensagem no chat sem ter configurado o token Gemini, o sistema exibe um aviso amigável com botão direto para abrir o diálogo **"Configurar Token Gemini"** sem perder o texto digitado.
- **Aba sem dados importados (Projeto Inativo)**: Se a aba atual ainda não tiver dados carregados no banco local, o chatbot avisa que a base daquela aba está vazia e orienta o usuário a importar o pacote ou sincronizar pelo GitHub, podendo ainda responder dúvidas gerais sobre a estrutura das tabelas da aba.
- **Privacidade e dados sensíveis (SRC e Egressos — Dados)**: Ao montar o contexto enviado à API do Gemini nas abas que contêm dados pessoais sensíveis (como CPF em `SRC` ou tabelas marcadas como `PII` em `Egressos — Dados`), o sistema envia apenas esquemas de colunas, estatísticas agregadas e contagens anônimas por categoria, nunca transmitindo CPFs, e-mails pessoais ou identificadores sensíveis individuais.
- **Falha de rede ou limite de cota da API Gemini (`429` / `503`)**: O sistema captura o erro na camada nativa e apresenta uma mensagem clara em português indicando se houve falha de conexão, chave inválida ou limite de requisições da conta Gemini, mantendo o histórico do chat intacto.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema DEVE fornecer o gerenciamento completo do **Token da API Gemini** (salvar, consultar status/dica mascarada dos últimos 4 caracteres, testar conectividade e remover) seguindo o mesmo fluxo de interface e armazenamento seguro local (`0600`) utilizado para o Token do GitHub.
- **FR-002**: O token completo do Gemini NUNCA deve ser retornado para a camada de interface após salvo, nem aparecer em mensagens de erro, logs ou arquivos de exportação de dados.
- **FR-003**: O sistema DEVE disponibilizar o **Agente de IA Chatbot (Gemini)** nas **5 abas de projeto** (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**) em **ambos os lugares**: como uma página dedicada **"🤖 Assistente IA"** no menu de navegação de cada aba e também como um painel expansível integrado diretamente no Dashboard Geral de cada aba, compartilhando o mesmo histórico de conversa da aba.
- **FR-004**: Ao receber uma pergunta do usuário em uma das 5 abas, o núcleo da aplicação DEVE construir automaticamente um contexto analítico fiel da aba ativa (incluindo contagens de registros por tabela, KPIs do dashboard, esquemas de colunas disponíveis e agregações relevantes à pergunta) para que o Gemini responda com base nos dados reais carregados.
- **FR-005**: O sistema DEVE proteger informações pessoais identificáveis (como CPF e e-mail pessoal no **SRC** e colunas de tabelas `PII` em **Egressos — Dados**), enviando ao provedor de IA apenas metadados de esquema e agregações/contagens estatísticas anonimizadas.
- **FR-006**: Quando o usuário solicitar gráficos ou visualizações ao chatbot, o agente DEVE produzir gráficos estruturados (barras horizontais, rosca/proporção ou colunas) calculados sobre os dados locais da aba ativa e exibi-los diretamente nas mensagens do chat, acompanhados de botões para **"🖼️ Baixar Imagem (PNG)"** e **"📌 Fixar no Dashboard"**.
- **FR-007**: O sistema DEVE operar em **Modo Híbrido de Geração de Imagens**: (1) renderizando gráficos e infográficos em imagem **PNG de alta resolução** com título, subtítulo, métricas e legenda 100% fiéis aos dados locais (garantindo funcionamento com qualquer chave Gemini), e (2) suportando geração de imagens via modelo de imagem da API Gemini quando solicitado pelo usuário, permitindo visualizar a imagem no chat e baixá-la localmente em PNG.
- **FR-008**: Todo gráfico gerado pelo chatbot sobre uma tabela da aba ativa DEVE oferecer a ação **"Fixar no Dashboard"**, salvando-o nos gráficos personalizados da aba para exibição permanente no Dashboard Geral e no painel da tabela.
- **FR-009**: O histórico de mensagens do chat (perguntas, respostas textuais, gráficos e imagens geradas) DEVE ser persistido no banco SQLite local isolado por aba (`scope: "horizon-v2" | "horizon" | "src" | "egressos" | "egressos-dados"`), mantendo a conversa sincronizada entre o painel do Dashboard e a página dedicada **"🤖 Assistente IA"** da mesma aba e permitindo limpeza completa (`"🗑️ Limpar Conversa"`) a qualquer momento.
- **FR-010**: As configurações do token Gemini e o histórico/gráficos do chatbot NÃO devem alterar o formato nem o conteúdo dos pacotes canônicos exportados pelas 5 abas (ZIP do Horizon/Horizon Legacy e JSONs do SRC, Egressos e Egressos — Dados).

### Key Entities

- **GeminiTokenConfig**: Configuração segura armazenada no arquivo local de credenciais da aplicação (`gemini_api_key` e modelo preferencial), exposta para a interface apenas como `{ has_token: bool, token_hint: Option<String>, model: String }`.
- **ChatMessage**: Mensagem persistida no SQLite local (`ai_chat_messages`, não exportada) vinculada a uma das 5 abas (`scope`), contendo `id`, `scope`, papel (`role: "user" | "assistant"`), texto em Markdown (`content`), lista opcional de gráficos gerados (`charts_json: Vec<GeneratedChartSpec>`), imagem opcional embutida/gerada (`image_data_url: Option<String>`) e carimbo de tempo (`created_at`).
- **GeneratedChartSpec**: Especificação de gráfico gerado pelo agente a partir da solicitação do usuário (`title`, `subtitle`, `kind`, `entity`, `group_by`, `metric`, `metric_field`, `filter_spec` e `items` calculados sobre os dados locais), pronta para renderização imediata no chat, exportação como imagem PNG ou fixação no Dashboard.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: O curador consegue cadastrar, testar e remover o Token da API Gemini em menos de 30 segundos usando o mesmo padrão visual do diálogo de Token do GitHub, com zero exposição da chave completa na interface ou em logs.
- **SC-002**: O Assistente IA está disponível e funcional em 100% das 5 abas (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**), respondendo perguntas sobre os dados reais carregados na aba ativa.
- **SC-003**: Em 100% das solicitações de gráficos ou imagens sobre dados existentes na aba ativa, o chatbot apresenta a visualização correspondente na conversa com opções funcionais para **baixar como imagem (PNG)** e **fixar no Dashboard**.
- **SC-004**: 100% dos pacotes exportados nas 5 abas permanecem idênticos ao formato canônico esperado, sem vazamento de chaves de API, históricos de chat ou configurações internas.

## Assumptions

- O usuário possui uma chave de API do Google Gemini (obtida no Google AI Studio) e conexão à internet no momento em que desejar fazer perguntas ao chatbot; todas as demais funcionalidades locais das 5 abas continuam funcionando integralmente offline.
- Por padrão, o sistema utilizará o modelo da família Gemini 3.8 (`gemini-3.8-flash`, com suporte a `gemini-3.8-flash-cyber` e `gemini-3.1-pro-preview`), migrando automaticamente qualquer modelo legado descontinuado, permitindo também renderizar gráficos e infográficos em imagem PNG de alta resolução diretamente no cliente/núcleo mesmo com chaves gratuitas do Google AI Studio.
- O armazenamento do token do Gemini compartilhará o mesmo cofre local com permissão `0600` (`sync_config.json`) já utilizado pelo Token do GitHub, mantendo um único ponto seguro de credenciais externas no diretório de dados da aplicação.
