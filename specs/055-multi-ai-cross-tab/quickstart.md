# Quickstart Validation Guide: Suporte Multi-Provedor de IA e 6ª Aba Analítica Global

**Feature**: `043-multi-ai-cross-tab` | **Date**: 2026-11-23

## Pré-requisitos

- Rust toolchain (`cargo test`) em `src-tauri/`
- Node.js + npm (`npm test`, `npm run build`) em `frontend/`
- Referência de contratos: [contracts/ipc-commands.md](./contracts/ipc-commands.md)
- Referência de dados: [data-model.md](./data-model.md)

## Validação Automatizada (Sem Rede Externa)

### 1. Testes do Núcleo Rust (`cargo test`)

```bash
cd src-tauri && cargo test
```

Deve validar:
- Persistência `0600` e migração retrocompatível de chave Gemini legada para o mapa `ai_providers` em `sync_domain.rs`;
- Adaptadores HTTP de todos os 3 protocolos (`gemini`, `anthropic`, `openai_compat` cobrindo OpenAI/ChatGPT, Mistral, OpenCode Zen, Groq, DeepSeek, OpenRouter, xAI, Perplexity, Ollama, LM Studio e Custom) contra `wiremock::MockServer`;
- Promoção automática ao remover o provedor ativo e garantia de 0 vazamento de chaves;
- Migração `009_global_pinned_charts.sql` (41 tabelas em `db.rs`) e isolamento de exportação canônica das 5 abas;
- Motor local de cruzamento multi-aba (`ai_cross_tab.rs`): status das 5 abas, cruzamento normalizado por `campus`, `ano`, `curso` e `resumo_abas`, geração de gráfico multi-série e bloqueio de PII de SRC e Egressos — Dados;
- Resolução das 48 rotas em `lib.rs` (incluindo `/ia-global` e `/ia-global/graficos`).

### 2. Testes e Build do Frontend (`npm test` + `npm run build`)

```bash
cd frontend && npm test && npm run build
```

Deve validar:
- Mapeamento das novas rotas `/ai/providers*`, `/ai/global/*` e preservação das rotas `/gemini/token*` em `api.test.js`;
- Diálogo multi-provedor (`AiProvidersDialog.test.jsx`): seleção de provedores (Gemini, ChatGPT, Claude, Mistral, OpenCode Zen, Ollama, Custom), salvamento mascarado, teste de conexão e remoção;
- Seletor rápido de provedor ativo global no cabeçalho do `AiChatbotPanel.test.jsx`;
- 6ª aba (`GlobalAiChatPage.test.jsx` e `GlobalPinnedChartsPage.test.jsx`): status das 5 bases, filtro de abas, renderização de gráfico cruzado multi-série, download PNG, fixação e exclusão de gráficos, e card da 6ª aba em `ProjectSelector`.

## Cenários End-to-End de Aceitação

1. **Migração Gemini + Novo Provedor**: Com uma chave Gemini existente, abrir o diálogo de configuração de IA, confirmar status ativo do Gemini, cadastrar um segundo provedor (ex.: ChatGPT, Claude, Mistral ou OpenCode Zen), testar a conexão e alternar o provedor ativo no cabeçalho do chat.
2. **6ª Aba — Visão Global e Cruzamento**: Abrir **IA Global** (`/ia-global`) pela tela de projetos, verificar os badges de status das 5 abas, pedir um cruzamento comparativo entre duas abas carregadas (ex.: *"Compare a distribuição por campus entre Horizon e SRC em um gráfico"*), baixar o gráfico em PNG e fixá-lo.
3. **Galeria de Gráficos Fixados**: Navegar para **"📊 Gráficos Fixados"** (`/ia-global/graficos`), confirmar que o gráfico cruzado permanece salvo após recarregar, testar o download PNG e a remoção.
4. **Integridade das Exportações**: Exportar os dados de qualquer uma das 5 abas e confirmar que nenhum dado de credenciais de IA, histórico global ou gráfico fixado altera o pacote canônico.
