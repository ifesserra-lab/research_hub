# Implementation Plan: Suporte Multi-Provedor de IA no Chatbot e 6ª Aba de Assistente Analítico Global com Cruzamento de Dados

**Branch**: `043-multi-ai-cross-tab` | **Date**: 2026-11-23 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/043-multi-ai-cross-tab/spec.md`

## Summary

Expandir o Assistente de IA do ResearchHub em duas frentes integradas:
1. **Suporte Multi-Provedor de IA (Global para todo o aplicativo)**: evoluir o cliente Gemini existente para uma arquitetura multi-provedor em Rust (`src-tauri/src/ai_providers.rs`) cobrindo **Google Gemini** (com migração automática das chaves já salvas), **OpenAI (ChatGPT)**, **Anthropic (Claude)**, **Mistral AI**, **OpenCode Zen** (nuvem via chave de API), **Groq**, **DeepSeek**, **OpenRouter**, **xAI (Grok)**, **Perplexity**, **provedores locais** (**Ollama**, **LM Studio**) e **Provedor Personalizado** compatível com o padrão OpenAI. A seleção do provedor/modelo ativo é global para todas as abas e acessível tanto pelo diálogo unificado quanto por um seletor rápido no cabeçalho do chat.
2. **6ª Aba Dedicada — Assistente Analítico Global (`/ia-global`)**: adicionar uma 6ª aba de nível superior ao lado das 5 abas de dados (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**), organizada em duas sub-visões internas no padrão visual das demais abas: **"💬 Chat Global"** (`/ia-global`, com status/seletor das 5 bases e conversa em largura total) e **"📊 Gráficos Fixados"** (`/ia-global/graficos`, galeria persistente de gráficos cruzados e individuais). O motor local em Rust (`src-tauri/src/ai_cross_tab.rs`) computa cruzamentos entre abas por dimensões comuns (`campus`, `ano`, `curso`, `categoria`, `resumo_abas`) com proteção rigorosa de PII, gera gráficos individuais e comparativos multi-série com download em PNG de alta resolução e persiste tudo localmente sem afetar os pacotes canônicos exportados.

## Technical Context

**Language/Version**: Rust 1.77.2+ (Edition 2021) no núcleo Tauri 2.0; JavaScript/JSX (React 18 + Astro 4.16 + Tailwind CSS 3.4) no frontend.

**Primary Dependencies**: `tauri 2.11`, `rusqlite 0.32` (`bundled`), `reqwest 0.12` (`rustls-tls`, `json`), `serde` / `serde_json`, `base64 0.22`, `wiremock 0.6` (dev), `@tauri-apps/api 2.11`, `vitest` + `@testing-library/react`.

**Storage**: SQLite em arquivo único (`hub.db`) no diretório de dados da aplicação — reutilizando `ai_chat_messages` com o novo escopo `"global"` e adicionando a 41ª tabela `global_pinned_charts` via migração `009_global_pinned_charts.sql` (`exported: false`) — + cofre local `sync_config.json` (permissão `0600`) estendido com `active_ai_provider` e `ai_providers` (preservando retrocompatibilidade com `gemini_token`/`gemini_model`).

**Testing**: `cargo test` (testes unitários e de integração HTTP determinísticos com `wiremock::MockServer` para todos os 3 protocolos de IA, testes de cruzamento multi-aba e bloqueio de PII contra SQLite em memória, testes de migração `db.rs` e verificação das 48 rotas em `lib.rs`) e `npm test` (`vitest` para `api.test.js`, `AiProvidersDialog.test.jsx`, `AiChatbotPanel.test.jsx`, `GlobalAiChatPage.test.jsx`, `GlobalPinnedChartsPage.test.jsx` e `ProjectSelector.test.jsx`).

**Target Platform**: Aplicação Desktop Linux e Windows (Tauri 2.0).

**Project Type**: `desktop-app` (Tauri 2.0 + Astro/React static frontend).

**Performance Goals**: Status das 5 abas e histórico global carregados em <50ms; cruzamentos locais e renderização de gráficos/infográficos PNG em <250ms; timeout configurável de 60s para chamadas a provedores de IA externos ou locais.

**Constraints**: Toda lógica de negócio, credenciais de IA, montagem de contexto multi-aba, cruzamento SQL, anonimização de PII e chamadas HTTP aos provedores residem exclusivamente em Rust (`src-tauri/src/`). Toda comunicação JS→Rust passa exclusivamente por `frontend/src/services/api.js`. Exportações canônicas das 5 abas permanecem 100% inalteradas.

**Scale/Scope**: 13 entradas de provedores (12 predefinidos + 1 personalizado ilimitado) via 3 adaptadores de protocolo; 6 abas de nível superior (5 bases + 1 IA Global); 41 tabelas no SQLite local; 48 rotas Astro embarcadas no binário.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. TDD Obrigatório**: **PASS** — todas as tasks seguirão estritamente o ciclo Red → Green → Refactor em `cargo test` e `npm test`.
- **II. Paridade Funcional Antes de Melhoria**: **PASS** — a tabela `global_pinned_charts` (`exported: false`), o escopo `"global"` em `ai_chat_messages` e os campos `active_ai_provider`/`ai_providers` em `sync_config.json` são estritamente internos e não alteram nenhum byte dos pacotes exportados das 5 abas (`SC-007`).
- **III. Testes Rigorosos (Rust e Front-end)**: **PASS** — todos os adaptadores HTTP (`gemini`, `anthropic`, `openai_compat`) aceitam `base_url` configurável para testes 100% offline e determinísticos com `wiremock::MockServer`; testes de rotas em `lib.rs` cobrem as novas páginas `/ia-global` e `/ia-global/graficos`.
- **IV. CRUD Completo e Operações Diretas**: **PASS** — CRUD completo para perfis de provedores de IA (listar, salvar/atualizar, testar, ativar, remover), histórico global (listar, enviar, limpar) e gráficos fixados globais (listar, fixar, baixar PNG, remover).
- **V. Aplicação Desktop Local e Autocontida**: **PASS** — nenhum servidor externo ou banco fora do SQLite embarcado; todas as operações de dados permanecem 100% offline, e provedores locais (Ollama/LM Studio) permitem até o uso offline do próprio chatbot.
- **VI. Lógica de Negócio em Rust**: **PASS** — catálogo de provedores, segurança de credenciais, chamadas HTTP, cruzamento SQL entre as 5 bases e proteção de PII ficam integralmente em Rust, com superfície IPC única em `frontend/src/services/api.js`.

*Post-Design Re-Check (after Phase 1)*: **PASS** — data model, contracts e quickstart respeitam integralmente todos os 6 princípios sem nenhuma violação.

## Project Structure

### Documentation (this feature)

```text
specs/043-multi-ai-cross-tab/
├── plan.md                  # Este arquivo (/speckit-plan)
├── research.md              # Decisões técnicas Phase 0
├── data-model.md            # Modelo de dados e catálogo de provedores Phase 1
├── quickstart.md            # Guia de validação Phase 1
├── contracts/
│   └── ipc-commands.md      # Contratos IPC e rotas Phase 1
└── tasks.md                 # Lista de tarefas TDD (/speckit-tasks)
```

### Source Code (repository root)

```text
src-tauri/
├── migrations/
│   └── 009_global_pinned_charts.sql  # NOVO: tabela global_pinned_charts (41ª tabela, exported: false)
├── src/
│   ├── ai_providers.rs       # NOVO: catálogo multi-provedor (Gemini, OpenAI, Claude, Mistral, OpenCode Zen, Groq, DeepSeek, OpenRouter, xAI, Perplexity, Ollama, LM Studio, Custom) e adaptadores HTTP (gemini, anthropic, openai_compat)
│   ├── ai_cross_tab.rs       # NOVO: overview das 5 bases, contexto consolidado multi-aba com proteção PII, motor local de cruzamento (campus/ano/curso/categoria/resumo_abas), séries multi-aba e CRUD de global_pinned_charts
│   ├── ai_chatbot.rs         # ATUALIZADO: escopo "global" em VALID_SCOPES, suporte multi-provedor e gráficos multi-série/infográficos SVG-PNG
│   ├── sync_domain.rs        # ATUALIZADO: persistência 0600 de active_ai_provider + ai_providers com migração retrocompatível de gemini_token
│   ├── db.rs                 # ATUALIZADO: registra 009_global_pinned_charts.sql (41 tabelas)
│   ├── commands.rs           # ATUALIZADO: comandos ai_providers_*, ai_global_overview, ai_send_global_message e ai_*_global_pinned_chart*
│   └── lib.rs                # ATUALIZADO: registra módulos, comandos e rotas /ia-global e /ia-global/graficos (48 rotas)

frontend/
├── src/
│   ├── components/
│   │   ├── AiProvidersDialog.jsx      # NOVO: modal unificado multi-provedor (substitui/envolve GeminiTokenDialog com 100% compatibilidade)
│   │   ├── GeminiTokenDialog.jsx      # ATUALIZADO: wrapper fino para AiProvidersDialog preservando compatibilidade de imports/testes
│   │   ├── AiChatbotPanel.jsx         # ATUALIZADO: seletor rápido global de provedor/modelo no cabeçalho e renderização de gráficos multi-série
│   │   ├── GlobalAiChatPage.jsx       # NOVO: sub-visão "💬 Chat Global" (status das 5 abas, seletor de escopo, chat multi-aba, gráficos cruzados, download PNG e Fixar Gráfico)
│   │   ├── GlobalPinnedChartsPage.jsx # NOVO: sub-visão "📊 Gráficos Fixados" (galeria persistente com visualização, download PNG e remoção)
│   │   └── ProjectSelector.jsx        # ATUALIZADO: adiciona 6ª aba/card "IA Global" (/ia-global)
│   ├── layouts/
│   │   └── GlobalAiDashboard.astro    # NOVO: layout da 6ª aba com menu lateral ("💬 Chat Global" e "📊 Gráficos Fixados")
│   ├── pages/
│   │   └── ia-global/
│   │       ├── index.astro            # NOVO: rota /ia-global
│   │       └── graficos.astro         # NOVO: rota /ia-global/graficos
│   └── services/
│       └── api.js                     # ATUALIZADO: rotas /ai/providers*, /ai/global/* e /ai/chat/global
└── tests/
    └── unit/
        ├── api.test.js                     # ATUALIZADO
        ├── AiProvidersDialog.test.jsx      # NOVO
        ├── AiChatbotPanel.test.jsx         # ATUALIZADO
        ├── GlobalAiChatPage.test.jsx       # NOVO
        ├── GlobalPinnedChartsPage.test.jsx # NOVO
        └── ProjectSelector.test.jsx        # ATUALIZADO
```

**Structure Decision**: Mantém rigorosamente a arquitetura desktop Tauri 2.0 + Astro/React, isolando os adaptadores multi-provedor em `ai_providers.rs` e o motor de cruzamento multi-aba em `ai_cross_tab.rs` para manter `ai_chatbot.rs` enxuto, modular e altamente testável.

## Complexity Tracking

Nenhuma violação da Constituição.
