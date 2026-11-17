# Research & Technical Decisions: Agente de IA Chatbot (Gemini) nas 5 Abas (`042-gemini-ai-chatbot`)

## R1. Armazenamento e Fluxo do Token da API Gemini (`FR-001`, `FR-002`)

- **Decision**: Estender `SyncConfigFile` em `src-tauri/src/sync_domain.rs` (`sync_config.json`, protegido com permissão `0600` no diretório de dados da aplicação do SO) adicionando os campos opcionais `gemini_token: Option<String>` e `gemini_model: Option<String>` (com default `"gemini-3.8-flash"`), expondo os comandos IPC `gemini_token_status`, `gemini_save_token`, `gemini_test_token` e `gemini_remove_token`. Modelos descontinuados como `gemini-2.5-flash` são migrados automaticamente.
- **Rationale**: O usuário solicitou expressamente que o token da IA seja colocado *"do mesmo modo que é colocado o github token"*. Reutilizar `sync_config.json` (com escrita atômica via `.tmp` e `chmod 0600`) garante exatamente a mesma postura de segurança auditada pela suíte de testes existente, mantendo `token_hint` (últimos 4 caracteres) e zero exposição da chave completa na UI ou em logs.
- **Alternatives considered**:
  - Salvar o token no `localStorage` do navegador/WebView (rejeitado: viola o Princípio VI da Constituição e exporia a chave no JavaScript).
  - Salvar no SQLite `hub.db` (rejeitado: `hub.db` gera snapshots de backup em reimportações; `sync_config.json` é o cofre local dedicado de credenciais de API externas com permissão `0600`).

## R2. Arquitetura do Agente Gemini em Rust e Contexto das 5 Abas (`FR-004`, `FR-005`)

- **Decision**: Criar o módulo `src-tauri/src/ai_chatbot.rs` que:
  1. Constrói um resumo estruturado e anonimizado (`WorkspaceAiContext`) da aba ativa (`scope: "horizon-v2" | "horizon" | "src" | "egressos" | "egressos-dados"`), contendo os KPIs e séries do `DashboardPayload`, a lista de tabelas e colunas disponíveis (`available_entities`) e agregações/rankings relevantes aos termos da pergunta do usuário.
  2. Filtra rigorosamente qualquer coluna ou tabela sensível/PII antes de montar o prompt (no `SRC`, omite `CPF`, `E-mail` e nomes individuais de `src_participacoes`, enviando apenas contagens por tipo/natureza/campus; em `Egressos — Dados`, omite registros individuais das 12 tabelas `publication == "pii"`, enviando apenas estatísticas agregadas).
  3. Envia a requisição HTTPS a partir do Rust (`reqwest`) para a API REST `generativelanguage.googleapis.com/v1beta/models/{model}:generateContent` solicitando saída JSON estruturada (`responseMimeType: "application/json"`) com texto em Markdown (`answer_markdown`), especificações de gráficos (`charts`) e prompt visual opcional (`image_prompt`), além de fallback determinístico local caso o modelo retorne texto livre.
- **Rationale**: Mantém 100% da lógica de negócio, montagem de contexto SQL/JSON, sanitização de PII e chamadas de rede no processo Rust (Princípio VI da Constituição), permitindo testes de integração determinísticos com `wiremock::MockServer` sem depender de rede real nos testes automatizados (Princípio III).
- **Alternatives considered**:
  - Chamar a API do Gemini diretamente do React via `fetch` (rejeitado: viola os Princípios V e VI da Constituição e exigiria expor a chave de API no frontend).

## R3. Modo Híbrido de Geração de Gráficos e Imagens PNG (`Clarification Q2`, `FR-006`, `FR-007`, `FR-008`)

- **Decision**: Implementar o **Modo Híbrido** solicitado:
  1. **Gráficos Estruturados Reais (`GeneratedChartSpec`)**: O agente retorna especificações `{ title, subtitle, kind, entity, group_by, metric, metric_field, filter_spec }` que o Rust avalia diretamente sobre os registros locais via `compute_custom_chart_section` (reutilizando o motor da `SEP-041`), garantindo que os números, percentagens e somas do gráfico sejam 100% exatos em relação ao banco SQLite local.
  2. **Geração de Imagem (`image_data_url` + Exportação PNG de Alta Resolução)**:
     - Se o usuário pedir uma imagem (`img` / infográfico / figura) e o endpoint de imagem do Gemini estiver disponível na conta ou quando solicitado, o backend/frontend fornece:
       - Um gerador de **Infográfico / Card Visual em SVG/PNG (`data:image/...` e Canvas 2x de alta resolução)** contendo o título, KPIs/dados solicitados, barras/rosca coloridas e rodapé institucional do ResearchHub, sempre disponível em qualquer chave Gemini gratuita ou paga;
       - Suporte adicional à chamada de geração de imagem da API Gemini quando habilitada na chave;
       - Botões diretos em cada resposta/gráfico para **"🖼️ Baixar Imagem (PNG)"** e **"📌 Fixar no Dashboard"** (que persiste na tabela `custom_dashboard_charts`).
- **Rationale**: Garante que 100% dos pedidos de gráficos e imagens funcionem com números exatos da base local (mesmo em chaves gratuitas do Google AI Studio onde modelos Imagen pagos podem retornar 403/404) e ainda permite exportar imagens PNG prontas para relatórios ou fixar o gráfico no Dashboard com 1 clique.
- **Alternatives considered**:
  - Depender exclusivamente do endpoint Imagen pago (rejeitado: falha em chaves gratuitas do AI Studio e alucina números em textos dentro de imagens).

## R4. Posicionamento Duplo e Persistência em SQLite (`Clarification Q1 & Q3`, `FR-003`, `FR-009`, `FR-010`)

- **Decision**:
  1. Criar a migração `src-tauri/migrations/008_ai_chat_messages.sql` com a tabela `ai_chat_messages` (`id`, `scope`, `role`, `content`, `charts_json`, `image_data_url`, `created_at`), isolada das tabelas exportadas (`40` tabelas no total no SQLite).
  2. Criar o componente reutilizável `frontend/src/components/AiChatbotPanel.jsx` e o diálogo `frontend/src/components/GeminiTokenDialog.jsx`.
  3. Integrar `AiChatbotPanel` em **ambos os lugares** nas 5 abas:
     - Como painel expansível/integrado dentro de `AnalyticsDashboard.jsx` no Dashboard Geral das 5 abas;
     - Em 5 páginas dedicadas no menu lateral de cada aba (`/horizon/assistente`, `/dashboard/assistente`, `/src/assistente`, `/egressos/assistente`, `/egressos-dados/assistente`) e registradas em `ROUTES` em `src-tauri/src/lib.rs`.
- **Rationale**: Atende integralmente às decisões `Q1` e `Q3` do `/speckit-clarify`, mantendo sincronia automática entre o painel do Dashboard e a página dedicada da mesma aba por compartilharem a tabela `ai_chat_messages` filtrada por `scope`.
