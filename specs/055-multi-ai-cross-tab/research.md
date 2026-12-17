# Phase 0 Research: Suporte Multi-Provedor de IA e 6ª Aba Analítica Global

**Feature**: `043-multi-ai-cross-tab` | **Date**: 2026-11-23

## 1. Arquitetura de Protocolos Multi-Provedor em Rust

- **Decision**: Implementar um roteador de provedores em `src-tauri/src/ai_providers.rs` baseado em **3 protocolos HTTP distintos** sobre `reqwest 0.12` (`rustls-tls`):
  1. **Gemini Native** (`gemini`): `POST {base_url}/models/{model}:generateContent` (com suporte a geração nativa de imagens via `:predict`).
  2. **Anthropic Messages** (`anthropic`): `POST {base_url}/messages` com cabeçalhos `x-api-key` e `anthropic-version: 2023-06-01`.
  3. **OpenAI-Compatible Chat Completions** (`openai_compat`): `POST {base_url}/chat/completions` com `Authorization: Bearer {key}` (opcional quando `requires_api_key == false`, como em Ollama/LM Studio/Custom local). Este único adaptador atende **OpenAI (ChatGPT)**, **Mistral AI**, **OpenCode Zen** (`https://opencode.ai/zen/v1`), **Groq**, **DeepSeek**, **OpenRouter**, **xAI (Grok)**, **Perplexity**, **Ollama**, **LM Studio** e **Provedor Personalizado**.
- **Rationale**: Mais de 90% dos provedores comerciais e locais de LLM adotaram o contrato `/chat/completions` da OpenAI. Mantendo apenas 3 adaptadores limpos em Rust (todos aceitando `base_url` injetável para `wiremock::MockServer`), atingimos cobertura máxima ("o máximo possível") com baixo acoplamento, zero SDKs pesados extras e 100% testável offline em CI.
- **Alternatives considered**:
  - Adicionar um crate SDK por provedor (`async-openai`, `anthropic-sdk`, etc.): rejeitado por inflar tempo de compilação, duplicar clientes TLS e quebrar uniformidade de tratamento de erros e mocks em testes.
  - Delegar chamadas HTTP ao frontend JS: rejeitado pela Constituição (Princípio VI — toda regra de negócio e credencial permanece exclusivamente em Rust).

## 2. Migração Retrocompatível de Credenciais em `sync_config.json`

- **Decision**: Estender `SyncConfigFile` em `src-tauri/src/sync_domain.rs` com:
  - `active_ai_provider: Option<String>` (global para todo o aplicativo, conforme Q2 da clarificação)
  - `ai_providers: BTreeMap<String, AiProviderSecretConfig>` (chave = `provider_id`, armazenando `api_key`, `model`, `base_url`, `custom_label`)
  - Preservar os campos legados `gemini_token` e `gemini_model` em leitura: se `ai_providers` não contiver `"gemini"` mas `gemini_token` estiver preenchido, o sistema projeta/migra automaticamente esse registro para `ai_providers["gemini"]` e define `active_ai_provider = Some("gemini")` caso ainda esteja vazio.
- **Rationale**: Garante **SC-002** (100% das chaves Gemini já salvas continuam funcionando sem ação do usuário) mantendo um único arquivo com permissão `0600` (`sync_config.json`) e sem expor nenhuma chave completa via IPC.
- **Alternatives considered**:
  - Criar um segundo arquivo `ai_config.json`: rejeitado para evitar fragmentação de segredos e manter a mesma política `0600` já testada em `sync_domain.rs`.

## 3. Extração Estruturada de Respostas e Gráficos Multi-Provedor

- **Decision**: Reutilizar o contrato de saída estruturada em JSON dentro do prompt de sistema (markdown + lista `charts` + `image_prompt` opcional), com parser resiliente em Rust que:
  - Extrai JSON puro ou cercado por blocos ```` ```json ````;
  - Faz fallback gracioso para texto puro caso um modelo menor (ex.: Ollama local) não retorne JSON estrito;
  - Suporta tanto gráficos simples (`items: Vec<ChartItem>`) quanto gráficos comparativos multi-série (`series: Vec<CrossTabSeries>`, `categories: Vec<String>`, `source_scopes: Vec<String>`).
- **Rationale**: Nem todos os provedores suportam `responseMimeType: "application/json"` da mesma forma (Anthropic, Perplexity e vários modelos locais não possuem esse campo idêntico). Instrução estruturada + extração robusta + fallback garante funcionamento uniforme em todos os provedores.
- **Alternatives considered**:
  - Exigir `function calling` / `tool_use` nativo de cada provedor: rejeitado por multiplicar divergências de schema entre provedores e falhar em modelos locais menores.

## 4. Motor Local de Cruzamento Multi-Aba e Proteção de PII

- **Decision**: Criar `src-tauri/src/ai_cross_tab.rs` contendo:
  - **Visão Consolidada de Status** (`get_global_workspaces_overview`): consulta contagens e status ativo/inativo das 5 abas (`horizon-v2`, `horizon`, `src`, `egressos`, `egressos-dados`) em uma única chamada SQLite.
  - **Construtor de Contexto Multi-Aba** (`build_global_context`): recebe `selected_scopes` (padrão: todas as 5 abas), combina contagens de tabelas, KPIs principais e distribuições pré-agregadas por dimensões comuns (`campus`, `ano`, `curso`, `modalidade/categoria`) com normalização local (trim, lowercase, remoção de acentos) para facilitar cruzamentos exatos.
  - **Avaliador Local de Gráficos Cruzados** (`evaluate_cross_tab_chart`): quando o modelo propõe um gráfico cruzado (`cross_dimension`: `"campus" | "ano" | "curso" | "resumo_abas" | "categoria"`, `source_scopes`: subconjunto das 5 abas), o núcleo Rust computa as séries diretamente no SQLite local para garantir 100% de fidelidade numérica, sem jamais incluir CPFs, e-mails pessoais ou linhas brutas de tabelas PII (`SRC` / `Egressos — Dados`).
- **Rationale**: Mantém a regra de ouro do aplicativo (toda consulta SQL e anonimização em Rust) e evita alucinações numéricas da IA em gráficos comparativos entre abas.
- **Alternatives considered**:
  - Enviar amostras brutas de todas as 5 abas para a IA cruzar no prompt: rejeitado por risco de vazamento de PII, estouro de janela de contexto e imprecisão numérica.

## 5. Persistência da 6ª Aba e Layout em Duas Sub-Visões

- **Decision**:
  - Adicionar o escopo `"global"` em `VALID_SCOPES` (`ai_chat_messages`) para reutilizar a tabela existente com isolamento completo das 5 abas.
  - Criar a migração `009_global_pinned_charts.sql` (`global_pinned_charts`, `exported: false`, 41ª tabela do banco) para persistir os gráficos fixados da 6ª aba (suportando séries simples e multi-série).
  - Expor a 6ª aba em `ProjectSelector.jsx` (`id: 'ai-global'`, `href: '/ia-global'`) com layout dedicado `GlobalAiDashboard.astro` contendo as duas sub-visões escolhidas na clarificação:
    - `/ia-global`: **"💬 Chat Global"** (status/seletor das 5 abas + chat em largura total)
    - `/ia-global/graficos`: **"📊 Gráficos Fixados"** (galeria persistente dos gráficos cruzados/individuais com download PNG e exclusão).
- **Rationale**: Reaproveita 100% dos padrões de navegação, testes de rotas (`ROUTES` em `lib.rs` de 46 → 48) e componentes visuais já consolidados no projeto.
- **Alternatives considered**:
  - Salvar gráficos cruzados dentro de `custom_dashboard_charts`: rejeitado porque `custom_dashboard_charts` modela uma única `entity` e `group_by` de uma única aba, enquanto gráficos cruzados combinam múltiplas abas e múltiplas séries.
