---

description: "Lista de tarefas TDD para Suporte Multi-Provedor de IA no Chatbot e 6ª Aba de Assistente Analítico Global com Cruzamento de Dados"
---

# Tasks: Suporte Multi-Provedor de IA no Chatbot e 6ª Aba de Assistente Analítico Global com Cruzamento de Dados

**Input**: Design documents from `/specs/043-multi-ai-cross-tab/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/ipc-commands.md`, `quickstart.md`

**Tests**: **OBRIGATÓRIOS** (Princípio I da Constituição — TDD estrito: escrever testes primeiro, ver falhar [Red], implementar até passar [Green] e refatorar).

**Organization**: Tarefas organizadas por User Story (US1 → US2 → US3 → US4) para entrega incremental e validação independente.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode rodar em paralelo (arquivos diferentes, sem dependências incompletas)
- **[Story]**: User Story correspondente (`[US1]`, `[US2]`, `[US3]`, `[US4]`)
- Todos os caminhos de arquivo são exatos a partir da raiz do repositório.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Verificar baseline de testes existente e preparar os novos arquivos de módulo e migração.

- [X] T001 Verificar baseline verde executando `cargo test` em `src-tauri/` e `npm test` em `frontend/`
- [X] T002 [P] Criar arquivo de migração vazio `src-tauri/migrations/009_global_pinned_charts.sql`
- [X] T003 [P] Criar esqueleto dos novos módulos Rust `src-tauri/src/ai_providers.rs` e `src-tauri/src/ai_cross_tab.rs` e declará-los em `src-tauri/src/lib.rs`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Migração da 41ª tabela SQLite, suporte ao escopo `"global"` e cofre `0600` multi-provedor retrocompatível com Gemini em `sync_domain.rs`.

**⚠️ CRITICAL**: Nenhuma User Story pode iniciar antes desta fase passar em `cargo test`.

### Tests (TDD — Red First)

- [X] T004 [P] Escrever testes de migração em `src-tauri/src/db.rs` verificando que `009_global_pinned_charts.sql` cria a 41ª tabela `global_pinned_charts` com colunas (`id`, `title`, `subtitle`, `kind`, `source_scopes`, `cross_dimension`, `chart_json`, `image_data_url`, `created_at`), índice `idx_global_pinned_charts_created` e `user_version == 9`
- [X] T005 [P] Escrever testes unitários em `src-tauri/src/sync_domain.rs` cobrindo: migração automática de `gemini_token`/`gemini_model` legados para `ai_providers["gemini"]` com `active_ai_provider == Some("gemini")`, salvamento/remoção de múltiplos provedores (`openai`, `anthropic`, `mistral`, `opencode`, `ollama`, `custom`), dica mascarada (`••••abcd`), promoção automática ao remover o provedor ativo, permissão `0600` e zero exposição de `api_key` completa na projeção `AiProvidersStateView`
- [X] T006 [P] Escrever teste unitário em `src-tauri/src/ai_chatbot.rs` verificando que `validate_scope("global")` retorna `Ok(())` e que mensagens em `ai_chat_messages` com `scope = 'global'` ficam isoladas das 5 abas

### Implementation (Green)

- [X] T007 Implementar SQL da tabela `global_pinned_charts` (`exported: false`) em `src-tauri/migrations/009_global_pinned_charts.sql` e registrar a migração em `MIGRATIONS` de `src-tauri/src/db.rs`
- [X] T008 Implementar `AiProviderSecretConfig`, `AiProviderProfileView`, `AiProvidersStateView`, `active_ai_provider` e `ai_providers` em `SyncConfigFile` com migração retrocompatível de `gemini_token` e promoção automática de provedor ativo em `src-tauri/src/sync_domain.rs`
- [X] T009 Adicionar `"global"` em `VALID_SCOPES` e estender `GeneratedChartPayload` com campos opcionais (`source_scopes`, `cross_dimension`, `categories`, `series: Vec<CrossTabSeries>`) mantendo compatibilidade total com gráficos existentes em `src-tauri/src/ai_chatbot.rs`

**Checkpoint**: `cargo test` verde para `db.rs`, `sync_domain.rs` e `ai_chatbot.rs`.

---

## Phase 3: User Story 1 - Configuração e Troca de Múltiplos Provedores de IA (Priority: P1) 🎯 MVP

**Goal**: Permitir configurar, testar, ativar globalmente e remover credenciais para Google Gemini, OpenAI (ChatGPT), Anthropic (Claude), Mistral AI, OpenCode Zen (nuvem), Groq, DeepSeek, OpenRouter, xAI (Grok), Perplexity, Ollama, LM Studio e Provedor Personalizado, com troca rápida global diretamente no cabeçalho do chatbot.

**Independent Test**: Abrir o diálogo de configuração de IA, confirmar chave Gemini legada preservada, cadastrar/testar outro provedor (ex.: ChatGPT, Claude, Mistral ou OpenCode Zen) ou provedor personalizado, alternar o provedor ativo no cabeçalho do chat e verificar que as respostas usam o provedor selecionado sem expor chaves.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T010 [P] [US1] Escrever testes unitários e de integração HTTP (`wiremock::MockServer`) em `src-tauri/src/ai_providers.rs` cobrindo: catálogo completo (13 provedores: `gemini`, `openai`, `anthropic`, `mistral`, `opencode`, `groq`, `deepseek`, `openrouter`, `xai`, `perplexity`, `ollama`, `lmstudio`, `custom`), adaptador Gemini, adaptador Anthropic (`x-api-key` + `anthropic-version`), adaptador OpenAI-compatível (`Authorization: Bearer` e modo local sem chave), parsing JSON estruturado com fallback para texto puro, `test_provider_connection` e mensagens de erro claras em português (401/403/429/timeout/serviço local offline)
- [X] T011 [P] [US1] Escrever testes de mapeamento de rotas IPC (`/ai/providers`, `/ai/providers/save`, `/ai/providers/active`, `/ai/providers/test`, `DELETE /ai/providers/:id` e preservação de `/gemini/token*`) em `frontend/tests/unit/api.test.js`
- [X] T012 [P] [US1] Escrever testes de componente em `frontend/tests/unit/AiProvidersDialog.test.jsx` cobrindo: listagem dos provedores predefinidos e personalizado, exibição de dica mascarada (`••••abcd`), formulário de chave/modelo/URL base (para Ollama/LM Studio/Custom), botões "Salvar", "Testar Conexão", "Definir como Ativo" e "Remover"

### Implementation for User Story 1 (Green)

- [X] T013 [US1] Implementar `PROVIDER_CATALOG` (12 predefinidos + `custom`), roteador de 3 protocolos (`gemini`, `anthropic`, `openai_compat`), geração de resposta estruturada (`call_active_provider`), teste de conectividade (`test_provider_connection`) e suporte a imagem nativa para provedores compatíveis (`gemini` e `openai`) em `src-tauri/src/ai_providers.rs`
- [X] T014 [US1] Implementar comandos Tauri `ai_providers_status`, `ai_provider_save`, `ai_provider_set_active`, `ai_provider_test` e `ai_provider_remove` em `src-tauri/src/commands.rs`, mantendo `gemini_*` delegando ao provedor `"gemini"`, e registrá-los no `invoke_handler` de `src-tauri/src/lib.rs`
- [X] T015 [US1] Adicionar rotas `/ai/providers`, `/ai/providers/save`, `/ai/providers/active`, `/ai/providers/test` e `DELETE /ai/providers/:id` em `frontend/src/services/api.js`
- [X] T016 [US1] Criar componente `frontend/src/components/AiProvidersDialog.jsx` com seletor de provedores (badges "Configurado" e "Ativo"), campos de chave mascarada, modelo sugerido/livre, URL base (para locais/personalizado), teste de conexão e remoção; atualizar `frontend/src/components/GeminiTokenDialog.jsx` como wrapper compatível para `AiProvidersDialog`
- [X] T017 [US1] Adicionar seletor rápido global de provedor/modelo ativo no cabeçalho de `frontend/src/components/AiChatbotPanel.jsx`, abrindo `AiProvidersDialog` quando o usuário clicar em configurar ou quando nenhum provedor estiver ativo

**Checkpoint**: User Story 1 funcional e validável independentemente com `cargo test` e `npm test`.

---

## Phase 4: User Story 2 - 6ª Aba Dedicada: Assistente Analítico Global com Visão de Todas as 5 Abas (Priority: P1)

**Goal**: Criar a 6ª aba de nível superior (**IA Global** em `/ia-global`) ao lado das 5 abas de dados, com layout em duas sub-visões internas (**"💬 Chat Global"** e **"📊 Gráficos Fixados"**), painel de status em tempo real das 5 bases, seletor de escopo (todas as 5 abas ou subconjunto) e respostas fundamentadas nos dados reais de múltiplas abas citando a origem.

**Independent Test**: Abrir a 6ª aba pela tela de projetos, verificar os indicadores de carregamento das 5 bases, restringir ou manter todas as abas selecionadas, enviar perguntas abrangendo 2+ abas e confirmar que o assistente retorna os números reais citando cada aba.

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T018 [P] [US2] Escrever testes unitários em `src-tauri/src/ai_cross_tab.rs` cobrindo: `get_global_workspaces_overview` (status ativo/vazio e totais das 5 abas em SQLite em memória), `build_global_context` com todas as 5 abas e com subconjunto selecionado, validação de escopos inválidos e verificação estrita de que CPFs/e-mails pessoais do SRC e registros individuais PII de Egressos — Dados NUNCA aparecem no contexto serializado
- [X] T019 [P] [US2] Escrever testes em `frontend/tests/unit/ProjectSelector.test.jsx` verificando o 6º card `"IA Global"` apontando para `"/ia-global"` e em `frontend/tests/unit/GlobalAiChatPage.test.jsx` verificando badges de status das 5 abas, checkboxes de seleção de escopo, envio de pergunta global, preservação do texto digitado quando nenhum provedor está configurado e estado vazio quando nenhuma base tem dados
- [X] T020 [P] [US2] Escrever teste de contrato IPC para `GET /ai/global/overview`, `GET /ai/chat/global`, `POST /ai/chat/global` e `DELETE /ai/chat/global` em `frontend/tests/unit/api.test.js`

### Implementation for User Story 2 (Green)

- [X] T021 [US2] Implementar `get_global_workspaces_overview` e `build_global_context` (consolidando contagens, KPIs e distribuições agregadas anonimizadas das abas selecionadas com filtro rigoroso de PII) em `src-tauri/src/ai_cross_tab.rs`
- [X] T022 [US2] Implementar comandos Tauri `ai_global_overview` e `ai_send_global_message` em `src-tauri/src/commands.rs` e registrá-los em `src-tauri/src/lib.rs`
- [X] T023 [US2] Adicionar rotas `GET /ai/global/overview`, `GET /ai/chat/global`, `POST /ai/chat/global` e `DELETE /ai/chat/global` em `frontend/src/services/api.js`
- [X] T024 [P] [US2] Adicionar o 6º projeto (`id: 'ai-global'`, `title: 'IA Global'`, `href: '/ia-global'`) em `DEFAULT_PROJECTS` de `frontend/src/components/ProjectSelector.jsx`
- [X] T025 [P] [US2] Criar layout dedicado `frontend/src/layouts/GlobalAiDashboard.astro` com menu lateral contendo as duas sub-visões **"💬 Chat Global"** (`/ia-global`) e **"📊 Gráficos Fixados"** (`/ia-global/graficos`), mais link `↩ Trocar projeto` e `Sair`
- [X] T026 [US2] Criar componente `frontend/src/components/GlobalAiChatPage.jsx` (barra superior com status/contagens das 5 bases, seletor de escopo de abas, seletor global de provedor/modelo, sugestões rápidas multi-aba, histórico persistido e botão limpar conversa) e página `frontend/src/pages/ia-global/index.astro`

**Checkpoint**: User Stories 1 e 2 funcionais e testáveis independentemente.

---

## Phase 5: User Story 3 - Cruzamento de Dados entre Abas e Geração de Gráficos Unificados (Priority: P1)

**Goal**: Permitir que o chatbot da 6ª aba compute cruzamentos locais normalizados entre diferentes abas (`campus`, `ano`, `curso`, `categoria`, `resumo_abas`), renderize gráficos individuais e comparativos multi-série na conversa, exporte imagens PNG de alta resolução e fixe/gerencie gráficos na sub-visão **"📊 Gráficos Fixados"**.

**Independent Test**: Na 6ª aba, solicitar um gráfico cruzando duas ou mais abas (ex.: distribuição por campus entre Horizon e SRC), verificar que as séries refletem os números exatos do SQLite local com legenda por aba, baixar em PNG de alta resolução, clicar em "📌 Fixar Gráfico" e confirmar persistência e exclusão na sub-visão `/ia-global/graficos`.

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T027 [P] [US3] Escrever testes unitários em `src-tauri/src/ai_cross_tab.rs` cobrindo: normalização de chaves (acentos/maiúsculas), `evaluate_cross_tab_chart` para dimensões `"campus"`, `"ano"`, `"curso"`, `"categoria"` e `"resumo_abas"` sobre dados simulados de múltiplas abas, comportamento claro quando não há interseção/dados, geração de infográfico SVG multi-série e CRUD completo de `global_pinned_charts` (`pin_global_chart`, `list_global_pinned_charts`, `delete_global_pinned_chart`)
- [X] T028 [P] [US3] Escrever testes de contrato IPC para `GET /ai/global/charts`, `POST /ai/global/charts` e `DELETE /ai/global/charts/:id` em `frontend/tests/unit/api.test.js`
- [X] T029 [P] [US3] Escrever testes de componente em `frontend/tests/unit/GlobalPinnedChartsPage.test.jsx` cobrindo: renderização de gráficos cruzados multi-série e individuais, badges das abas de origem, botão "🖼️ Baixar Imagem (PNG)", remoção de gráfico fixado e estado vazio

### Implementation for User Story 3 (Green)

- [X] T030 [US3] Implementar motor de cruzamento normalizado (`evaluate_cross_tab_chart`), renderizador de infográfico SVG comparativo multi-série com legenda por aba e CRUD de `global_pinned_charts` em `src-tauri/src/ai_cross_tab.rs` (integrando com `ai_send_global_message`)
- [X] T031 [US3] Implementar comandos Tauri `ai_list_global_pinned_charts`, `ai_pin_global_chart` e `ai_delete_global_pinned_chart` em `src-tauri/src/commands.rs` e registrá-los em `src-tauri/src/lib.rs`
- [X] T032 [US3] Adicionar rotas `GET /ai/global/charts`, `POST /ai/global/charts` e `DELETE /ai/global/charts/:id` em `frontend/src/services/api.js`
- [X] T033 [US3] Adicionar renderização interativa de gráficos comparativos multi-série (`grouped_bar`), exportação em PNG de alta resolução via Canvas e ação **"📌 Fixar Gráfico"** em `frontend/src/components/GlobalAiChatPage.jsx` (reaproveitando utilitários visuais compartilhados com `AiChatbotPanel.jsx`)
- [X] T034 [US3] Criar componente `frontend/src/components/GlobalPinnedChartsPage.jsx` e página `frontend/src/pages/ia-global/graficos.astro` para a sub-visão **"📊 Gráficos Fixados"**

**Checkpoint**: User Stories 1, 2 e 3 completas e validadas.

---

## Phase 6: User Story 4 - Consistência Multi-Provedor nas 5 Abas Existentes e Persistência Isolada (Priority: P2)

**Goal**: Garantir que o provedor/modelo ativo global funcione de forma uniforme também nas 5 abas individuais (Horizon, Horizon Legacy, SRC, Egressos, Egressos — Dados), preservando Modo Híbrido de imagens, isolamento de históricos ao limpar conversa e 100% de fidelidade nas exportações canônicas.

**Independent Test**: Ativar um provedor não-Gemini (ex.: Claude ou OpenAI), enviar perguntas em uma das 5 abas e na 6ª aba, limpar o histórico da 6ª aba confirmando que as 5 abas e os gráficos fixados permanecem intactos, e exportar dados das abas confirmando saída canônica idêntica.

### Tests for User Story 4 (TDD — Red First) ⚠️

- [X] T035 [P] [US4] Escrever teste de integração em `src-tauri/src/ai_chatbot.rs` verificando que `ai_send_message` em qualquer uma das 5 abas utiliza o provedor ativo global (incluindo fallback claro quando o usuário pede imagem ilustrativa em provedor texto-only) e que limpar `scope = "global"` não apaga mensagens das outras 5 abas nem `global_pinned_charts`
- [X] T036 [P] [US4] Atualizar `frontend/tests/unit/AiChatbotPanel.test.jsx` para testar a troca rápida do provedor ativo global no cabeçalho do chat das 5 abas preservando o histórico atual e a preservação do texto digitado quando nenhum provedor está configurado

### Implementation for User Story 4 (Green)

- [X] T037 [US4] Atualizar `ai_send_message` em `src-tauri/src/commands.rs` para rotear todas as 5 abas pelo provedor ativo global via `src-tauri/src/ai_providers.rs`, mantendo Modo Híbrido (PNG local para 100% dos provedores + imagem nativa quando suportado + aviso claro caso contrário)
- [X] T038 [US4] Garantir sincronização visual da seleção ativa global de provedor/modelo em `frontend/src/components/AiChatbotPanel.jsx` e `frontend/src/components/GlobalAiChatPage.jsx`

**Checkpoint**: Todas as 4 User Stories integradas e consistentes em todo o aplicativo.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Build estático completo, validação das 48 rotas embarcadas, regressão completa e auditoria de segurança/privacidade.

- [X] T039 Executar `npm test && npm run build` em `frontend/` para gerar os assets estáticos atualizados (incluindo `/ia-global` e `/ia-global/graficos`) e atualizar `ROUTES` em `src-tauri/src/lib.rs` (48 rotas)
- [X] T040 Executar `cargo test` completo em `src-tauri/` validando as 48 rotas em `lib.rs`, a 41ª tabela em `db.rs`, todos os testes `wiremock` multi-provedor, os cruzamentos multi-aba, o bloqueio de PII e a integridade das exportações canônicas das 5 abas
- [X] T041 Revisar o checklist final de `specs/043-multi-ai-cross-tab/quickstart.md` garantindo zero vazamento de chaves, zero regressões nos testes existentes e código limpo sem warnings críticos

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Sem dependências — inicia imediatamente.
- **Phase 2 (Foundational)**: Depende da Phase 1 — **BLOQUEIA** US1, US2, US3 e US4.
- **Phase 3 (US1 — Multi-Provedor)**: Depende da Phase 2. Entrega o MVP multi-provedor.
- **Phase 4 (US2 — 6ª Aba Global)**: Depende da Phase 2 e consome `call_active_provider` da US1 (`T013`).
- **Phase 5 (US3 — Cruzamento e Gráficos Fixados)**: Depende da Phase 4 (estende a 6ª aba com cruzamento multi-série e sub-visão `/ia-global/graficos`).
- **Phase 6 (US4 — Consistência nas 5 Abas)**: Depende da Phase 3 (US1) e Phase 5 (US3).
- **Phase 7 (Polish)**: Depende de todas as fases anteriores.

### Parallel Opportunities

- **Phase 1**: `T002` e `T003` em paralelo.
- **Phase 2**: Testes `T004`, `T005` e `T006` em paralelo.
- **Phase 3 (US1)**: Testes `T010`, `T011` e `T012` em paralelo.
- **Phase 4 (US2)**: Testes `T018`, `T019` e `T020` em paralelo; `T024` (`ProjectSelector.jsx`) e `T025` (`GlobalAiDashboard.astro`) em paralelo.
- **Phase 5 (US3)**: Testes `T027`, `T028` e `T029` em paralelo.
- **Phase 6 (US4)**: Testes `T035` e `T036` em paralelo.

---

## Implementation Strategy

### MVP First (User Story 1)

1. Concluir Phase 1 (Setup) + Phase 2 (Foundational).
2. Concluir Phase 3 (US1 — Multi-Provedor) e validar `cargo test` + `npm test`.
3. Avançar incrementalmente para Phase 4 (US2 — 6ª Aba Global), Phase 5 (US3 — Cruzamento e Gráficos Fixados) e Phase 6 (US4 — Consistência nas 5 Abas).
4. Finalizar com Phase 7 (`npm run build` + `cargo test` completo validando as 48 rotas e exportações canônicas).
