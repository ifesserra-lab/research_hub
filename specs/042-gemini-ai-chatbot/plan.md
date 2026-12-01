# Implementation Plan: Agente de IA Chatbot (Gemini) com Respostas Contextualizadas, Geração de Gráficos e Imagens nas 5 Abas

**Branch**: `042-gemini-ai-chatbot` | **Date**: 2026-11-17 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/042-gemini-ai-chatbot/spec.md`

## Summary

Incluir um **Agente de IA Chatbot baseado no Google Gemini** disponível nas **5 abas de projeto** (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**), posicionado tanto em uma página dedicada **"🤖 Assistente IA"** no menu lateral de cada aba quanto em um painel integrado ao **Dashboard Geral** da aba. O gerenciamento do token da API Gemini segue o mesmo padrão visual e de segurança local (`sync_config.json` com permissão `0600`, `token_hint` dos últimos 4 caracteres, teste de conexão e remoção) do Token do GitHub. O agente responde perguntas sobre os dados reais da aba ativa, gera gráficos estruturados sobre o banco local (com opção de **Fixar no Dashboard**) e gera imagens/infográficos em alta resolução com as informações solicitadas (com opção de **Baixar Imagem PNG**), mantendo histórico persistido no SQLite local por aba (`ai_chat_messages`).

## Technical Context

**Language/Version**: Rust 1.77.2+ (Edition 2021) no núcleo Tauri 2.0; JavaScript/JSX (React 18 + Astro 4.16 + Tailwind CSS 3.4) no frontend.

**Primary Dependencies**: `tauri 2.11`, `rusqlite 0.32` (`bundled`), `reqwest 0.12` (`rustls-tls`, `json`), `serde` / `serde_json`, `base64 0.22`, `wiremock 0.6` (dev), `@tauri-apps/api 2.11`, `vitest` + `@testing-library/react`.

**Storage**: SQLite em arquivo único no diretório de dados da aplicação (`hub.db`, adicionando a 40ª tabela `ai_chat_messages` via migração `008_ai_chat_messages.sql`, não exportada) + arquivo `sync_config.json` com permissão `0600` para o token Gemini.

**Testing**: `cargo test` (testes unitários em `sync_domain.rs`, `db.rs`, `ai_chatbot.rs` e testes de integração HTTP com `wiremock`) e `npm test` (`vitest` para `api.test.js`, `GeminiTokenDialog.test.jsx` e `AiChatbotPanel.test.jsx`).

**Target Platform**: Aplicação Desktop Linux e Windows (Tauri 2.0).

**Project Type**: `desktop-app` (Tauri 2.0 + Astro/React static frontend).

**Performance Goals**: Renderização imediata do histórico local (<50ms); geração de gráficos/infográficos locais em <200ms; timeout configurável de 45s para chamadas à API Gemini.

**Constraints**: Toda lógica de negócio, montagem de contexto SQL, anonimização de PII e chamadas HTTPS à API Gemini residem em Rust (`src-tauri/src/`). Toda comunicação JS→Rust passa exclusivamente por `frontend/src/services/api.js`.

**Scale/Scope**: 5 workspaces (~70.545 linhas no Horizon/Horizon Legacy, ações/participações no SRC, 21 tabelas em Egressos e 39 tabelas em Egressos — Dados), 5 novas páginas Astro `/assistente` + integração nos 5 Dashboards.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. TDD Obrigatório**: **PASS** — todas as tasks em `tasks.md` seguirão a ordem Red → Green → Refactor em Rust (`cargo test`) e no frontend (`npm test`).
- **II. Paridade Funcional Antes de Melhoria**: **PASS** — a tabela `ai_chat_messages` (`exported: false`) e o campo `gemini_token` em `sync_config.json` são estritamente internos e não alteram nenhum byte dos pacotes ZIP/JSON exportados (`SC-004`).
- **III. Testes Rigorosos (Rust e Front-end)**: **PASS** — o cliente Gemini em Rust aceita `base_url` configurável para testes determinísticos com `wiremock::MockServer` sem depender de rede externa na CI.
- **IV. CRUD Completo e Operações Diretas**: **PASS** — gerenciamento completo de token (salvar, ler status, testar, remover) e de mensagens/gráficos do chat (listar, enviar, fixar gráfico no dashboard, limpar conversa).
- **V. Aplicação Desktop Local e Autocontida**: **PASS** — todas as funcionalidades locais continuam 100% offline; o chatbot consulta o Gemini apenas quando acionado pelo usuário.
- **VI. Lógica de Negócio em Rust**: **PASS** — coleta de contexto do banco, sanitização de PII, cálculo de séries de gráficos e chamadas HTTP ao Gemini ficam em `src-tauri/src/ai_chatbot.rs` e `src-tauri/src/sync_domain.rs`, com roteamento único em `frontend/src/services/api.js`.

## Project Structure

### Documentation (this feature)

```text
specs/042-gemini-ai-chatbot/
├── plan.md              # Este arquivo (/speckit-plan)
├── research.md          # Decisões técnicas Phase 0
├── data-model.md        # Modelo de dados Phase 1
├── quickstart.md        # Guia de validação Phase 1
├── contracts/
│   └── ipc-commands.md  # Contratos IPC e rotas Phase 1
└── tasks.md             # Lista de tarefas TDD (/speckit-tasks)
```

### Source Code (repository root)

```text
src-tauri/
├── migrations/
│   └── 008_ai_chat_messages.sql
├── src/
│   ├── ai_chatbot.rs        # NOVO: contexto das 5 abas, cliente Gemini, geração híbrida de gráficos e infográficos SVG/PNG
│   ├── sync_domain.rs       # ATUALIZADO: persistência 0600 de gemini_token, gemini_model e gemini_token_hint
│   ├── db.rs                # ATUALIZADO: registra 008_ai_chat_messages.sql (40 tabelas)
│   ├── commands.rs          # ATUALIZADO: comandos gemini_* e ai_*
│   └── lib.rs               # ATUALIZADO: registra comandos e as 5 novas rotas /assistente em ROUTES

frontend/
├── src/
│   ├── components/
│   │   ├── GeminiTokenDialog.jsx  # NOVO: modal idêntico ao TokenDialog do GitHub para salvar/testar/remover a chave Gemini
│   │   ├── AiChatbotPanel.jsx     # NOVO: interface do Chatbot (histórico, sugestões, gráficos, infográficos PNG, download PNG e Fixar no Dashboard)
│   │   └── AnalyticsDashboard.jsx # ATUALIZADO: inclui painel expansível do Assistente IA Gemini no Dashboard das 5 abas
│   ├── layouts/
│   │   ├── HorizonDashboard.astro       # ATUALIZADO: link "🤖 Assistente IA" (/horizon/assistente)
│   │   ├── Dashboard.astro              # ATUALIZADO: link "🤖 Assistente IA" (/dashboard/assistente)
│   │   ├── SrcDashboard.astro           # ATUALIZADO: link "🤖 Assistente IA" (/src/assistente)
│   │   ├── EgressosDashboard.astro      # ATUALIZADO: link "🤖 Assistente IA" (/egressos/assistente)
│   │   └── EgressosDadosDashboard.astro # ATUALIZADO: link "🤖 Assistente IA" (/egressos-dados/assistente)
│   ├── pages/
│   │   ├── horizon/assistente.astro        # NOVO
│   │   ├── dashboard/assistente.astro      # NOVO
│   │   ├── src/assistente.astro            # NOVO
│   │   ├── egressos/assistente.astro       # NOVO
│   │   └── egressos-dados/assistente.astro # NOVO
│   └── services/
│       └── api.js                          # ATUALIZADO: rotas /gemini/token* e /ai/chat*
└── tests/
    └── unit/
        ├── api.test.js                # ATUALIZADO
        ├── GeminiTokenDialog.test.jsx # NOVO
        └── AiChatbotPanel.test.jsx    # NOVO
```

**Structure Decision**: Mantém a arquitetura desktop Tauri 2.0 + Astro/React, concentrando toda a inteligência de contexto, proteção de PII, cliente HTTP Gemini e persistência em `src-tauri/src/ai_chatbot.rs` e `src-tauri/src/sync_domain.rs`, e expondo o assistente nas 5 abas tanto no Dashboard quanto nas 5 páginas `/assistente`.

## Complexity Tracking

Nenhuma violação da Constituição.
