# Tasks: Agente de IA Chatbot (Gemini) com Respostas Contextualizadas, Geração de Gráficos e Imagens nas 5 Abas

**Input**: Design documents from `/specs/042-gemini-ai-chatbot/` (`plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/ipc-commands.md`, `quickstart.md`)
**Branch**: `042-gemini-ai-chatbot`
**Prerequisites**: `plan.md` (required), `spec.md` (required), `data-model.md`, `contracts/ipc-commands.md`, `research.md`, `quickstart.md`
**Tests**: Mandated by project constitution (`AGENTS.md` and `.specify/memory/constitution.md` Principle I & III). Test tasks are written first and must fail before implementation.

## Format: `- [ ] [TaskID] [P?] [Story?] Description with file path`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., `[US1]`, `[US2]`, `[US3]`)
- Include exact file paths in descriptions

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Database schema initialization and migration registration for AI chat messages.

- [X] T001 Create SQLite migration file `src-tauri/migrations/008_ai_chat_messages.sql` creating table `ai_chat_messages` (`id INTEGER PRIMARY KEY AUTOINCREMENT`, `scope TEXT NOT NULL`, `role TEXT NOT NULL`, `content TEXT NOT NULL`, `charts_json TEXT NOT NULL DEFAULT '[]'`, `image_data_url TEXT`, `created_at TEXT NOT NULL DEFAULT (datetime('now'))`) and index `idx_ai_chat_messages_scope` on `(scope, id ASC)`.
- [X] T002 Register migration `008_ai_chat_messages.sql` in `MIGRATIONS` array in `src-tauri/src/db.rs` and update migration idempotency test `migrations_are_idempotent`.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure for Gemini credentials in `sync_config.json` and base AI data structures/repository.

**⚠️ CRITICAL**: Must complete before any user story can be implemented.

- [X] T003 Unit tests for `gemini_token` and `gemini_model` persistence (`0600` permissions, masked `token_hint`, and isolated config loading) in `src-tauri/src/sync_domain.rs`.
- [X] T004 Implement `gemini_token`, `gemini_model`, `GeminiTokenStatusView`, and config loading/saving helpers in `src-tauri/src/sync_domain.rs`.
- [X] T005 Unit tests for `ai_chat_messages` SQLite repository (`insert_message`, `list_messages_by_scope`, `clear_messages_by_scope`) in `src-tauri/src/ai_chatbot.rs`.
- [X] T006 Implement data models (`AiChatMessageRecord`, `GeneratedChartPayload`, `AskAiChatbotInput`, `WorkspaceAiContext`) and SQLite persistence functions in `src-tauri/src/ai_chatbot.rs`.

**Checkpoint**: Foundational models, schema migration, and credentials storage ready.

---

## Phase 3: User Story 1 - Configuração Segura do Token da IA Gemini (Priority: P1) 🎯 MVP

**Goal**: Permitir configurar, visualizar status mascarado (`token_hint`), testar conectividade e remover a chave de API do Google Gemini com armazenamento seguro local (`0600`), espelhando o fluxo de UX do Token do GitHub.

**Independent Test**: Abrir o diálogo `GeminiTokenDialog`, salvar um token, verificar que apenas os últimos 4 caracteres são exibidos (`token_hint`), testar a conectividade via mock HTTP (`wiremock`) e remover o token verificando a atualização imediata de status.

### Tests for User Story 1 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T007 [P] [US1] Integration tests using `wiremock::MockServer` for `gemini_test_token` (valid token, invalid token `400`/`403`, rate limit `429`) in `src-tauri/src/ai_chatbot.rs`.
- [X] T008 [P] [US1] IPC contract unit tests for `/gemini/token` (GET, POST, DELETE) and `/gemini/token/test` (POST) in `frontend/tests/unit/api.test.js`.
- [X] T009 [P] [US1] Component unit tests for `GeminiTokenDialog.jsx` (masked token display, save token, test connection, remove token, error state) in `frontend/tests/unit/GeminiTokenDialog.test.jsx`.

### Implementation for User Story 1

- [X] T010 [US1] Implement `test_gemini_token` HTTP client calling Gemini `v1beta/models` with 45-second timeout and configurable base URL for testing in `src-tauri/src/ai_chatbot.rs`.
- [X] T011 [US1] Expose commands `gemini_token_status`, `gemini_save_token`, `gemini_test_token`, and `gemini_remove_token` in `src-tauri/src/commands.rs` and register in `src-tauri/src/lib.rs`.
- [X] T012 [US1] Implement API routes `/gemini/token` (GET, POST, DELETE) and `/gemini/token/test` (POST) bridging to Tauri invoke commands in `frontend/src/services/api.js`.
- [X] T013 [US1] Create modal component `frontend/src/components/GeminiTokenDialog.jsx` matching `TokenDialog.jsx` UX with token input, model selector, status badge, test button, and remove action.

**Checkpoint**: User Story 1 complete — Token do Gemini configurável, testável e gerenciável nas 5 abas com segurança local `0600`.

---

## Phase 4: User Story 2 - Chatbot Analítico Contextualizado nas 5 Abas (Priority: P1)

**Goal**: Fornecer o Chatbot Gemini nas 5 abas (**Horizon**, **Horizon Legacy**, **SRC**, **Egressos** e **Egressos — Dados**), acessível tanto no Dashboard Geral quanto em 5 páginas dedicadas **"🤖 Assistente IA"**, respondendo perguntas com contexto real do banco local, histórico isolado por aba e sanitização rigorosa de PII.

**Independent Test**: Carregar dados em qualquer uma das 5 abas, enviar perguntas no chat, verificar que as respostas utilizam os dados reais da aba ativa sem expor CPFs ou campos sensíveis, alternar entre abas confirmando histórico isolado, e testar o botão "Limpar Conversa".

### Tests for User Story 2 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T014 [P] [US2] Unit tests for analytical context extraction and PII redaction across all 5 scopes (`"horizon-v2"`, `"horizon"`, `"src"`, `"egressos"`, `"egressos-dados"`) in `src-tauri/src/ai_chatbot.rs`.
- [X] T015 [P] [US2] Integration tests with `wiremock::MockServer` for `ai_send_message` with prompt framing and structured JSON response parsing in `src-tauri/src/ai_chatbot.rs`.
- [X] T016 [P] [US2] IPC contract unit tests for `/ai/chat` (GET, POST, DELETE) in `frontend/tests/unit/api.test.js`.
- [X] T017 [P] [US2] Component unit tests for `AiChatbotPanel.jsx` (history rendering, sending message, domain suggestion chips, clear chat, token missing alert) in `frontend/tests/unit/AiChatbotPanel.test.jsx`.

### Implementation for User Story 2

- [X] T018 [US2] Implement `build_workspace_context` in `src-tauri/src/ai_chatbot.rs` extracting table counts, KPIs, available entity columns, and category aggregations while stripping PII (no CPFs/emails in SRC, no individual records from PII tables in Egressos — Dados).
- [X] T019 [US2] Implement `send_message_to_gemini` in `src-tauri/src/ai_chatbot.rs` with 45s timeout, system prompt, conversation history, Gemini `generateContent` API call, and structured JSON parsing with markdown fallback.
- [X] T020 [US2] Expose commands `ai_list_messages`, `ai_send_message`, and `ai_clear_messages` in `src-tauri/src/commands.rs` and register in `src-tauri/src/lib.rs`.
- [X] T021 [US2] Implement API routes `/ai/chat?scope={scope}` (GET, DELETE) and `/ai/chat` (POST) in `frontend/src/services/api.js`.
- [X] T022 [US2] Create reusable component `frontend/src/components/AiChatbotPanel.jsx` with chat message stream, Markdown formatting, quick suggestion chips per scope, token modal trigger, and "Limpar Conversa".
- [X] T023 [P] [US2] Embed `AiChatbotPanel` into the general dashboard view in `frontend/src/components/AnalyticsDashboard.jsx`.
- [X] T024 [P] [US2] Create 5 dedicated Astro pages: `frontend/src/pages/horizon/assistente.astro`, `frontend/src/pages/dashboard/assistente.astro`, `frontend/src/pages/src/assistente.astro`, `frontend/src/pages/egressos/assistente.astro`, and `frontend/src/pages/egressos-dados/assistente.astro`.
- [X] T025 [P] [US2] Add `"🤖 Assistente IA"` navigation link to sidebar layouts: `frontend/src/layouts/HorizonDashboard.astro`, `frontend/src/layouts/Dashboard.astro`, `frontend/src/layouts/SrcDashboard.astro`, `frontend/src/layouts/EgressosDashboard.astro`, and `frontend/src/layouts/EgressosDadosDashboard.astro`.
- [X] T026 [US2] Register 5 new assistant routes (`/horizon/assistente`, `/dashboard/assistente`, `/src/assistente`, `/egressos/assistente`, `/egressos-dados/assistente`) in `ROUTES` in `src-tauri/src/lib.rs` and update `contagem_de_rotas_bate_com_o_menu_lateral` test to expect 46 routes.

**Checkpoint**: User Story 2 complete — Chatbot analítico funcionando no Dashboard e em páginas dedicadas nas 5 abas com contexto real e proteção de PII.

---

## Phase 5: User Story 3 - Geração de Gráficos e Imagens sob Demanda pelo Chatbot (Priority: P1)

**Goal**: Permitir que o Chatbot gere gráficos interativos e infográficos visuais em PNG de alta resolução com base nas informações solicitadas, oferecendo botões para **"🖼️ Baixar Imagem (PNG)"** e **"📌 Fixar no Dashboard"**.

**Independent Test**: Pedir um gráfico ou imagem na conversa, verificar que o gráfico é renderizado com dados calculados sobre o SQLite local, clicar em "📌 Fixar no Dashboard" e verificar sua persistência em `custom_dashboard_charts`, e clicar em "🖼️ Baixar Imagem (PNG)" validando a geração do arquivo PNG.

### Tests for User Story 3 ⚠️

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation**

- [X] T027 [P] [US3] Unit tests in `src-tauri/src/ai_chatbot.rs` for chart spec evaluation via `compute_custom_chart_section` and SVG/PNG visual card generation.
- [X] T028 [P] [US3] Component unit tests in `frontend/tests/unit/AiChatbotPanel.test.jsx` for rendering chart items, triggering "Fixar no Dashboard", and triggering "Baixar Imagem (PNG)".

### Implementation for User Story 3

- [X] T029 [US3] Implement chart calculation logic (`compute_custom_chart_section` integration) and high-resolution SVG/PNG data URL generation in `src-tauri/src/ai_chatbot.rs`.
- [X] T030 [US3] Integrate chart visual rendering (bar, donut, columns), "📌 Fixar no Dashboard" action (invoking `POST /custom-charts`), and "🖼️ Baixar Imagem (PNG)" download in `frontend/src/components/AiChatbotPanel.jsx`.

**Checkpoint**: User Story 3 complete — Chatbot gera gráficos e imagens PNG sob demanda, permitindo download e fixação no Dashboard.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Verificação de integridade, testes de não-regressão e validação do fluxo ponta a ponta.

- [X] T031 [P] Verify export packages integrity (`SC-004`) ensuring `ai_chat_messages` is excluded from `registry::exported()` and `gemini_token` is absent from all 5 export routines (ZIP/JSON) via tests in `src-tauri/src/export.rs`.
- [X] T032 Execute full backend test suite `cargo test` in `src-tauri/` to ensure zero regressions across all modules.
- [X] T033 Execute full frontend test suite `npm test` and build check `npm run build` in `frontend/` to verify all 46 Astro routes build cleanly.
- [X] T034 End-to-end smoke test validating `quickstart.md` workflow (token management, chat interactions, chart generation, PNG download, and dashboard pinning).

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately.
- **Foundational (Phase 2)**: Depends on Setup completion — BLOCKS all user stories.
- **User Story 1 (Phase 3)**: Depends on Foundational completion. Delivers MVP for Gemini credentials management.
- **User Story 2 (Phase 4)**: Depends on Foundational (Phase 2) and User Story 1 (Phase 3). Delivers core contextual chatbot across all 5 workspaces.
- **User Story 3 (Phase 5)**: Depends on User Story 2 (Phase 4). Delivers chart and image generation on top of the chat engine.
- **Polish (Phase 6)**: Depends on all user stories being complete.

### User Story Dependencies

```
[Phase 1: Setup] ──► [Phase 2: Foundational]
                             │
                             ▼
                    [Phase 3: US1 - Token Gemini (MVP)]
                             │
                             ▼
                    [Phase 4: US2 - Chatbot Contextualizado (5 Abas)]
                             │
                             ▼
                    [Phase 5: US3 - Geração de Gráficos e Imagens]
                             │
                             ▼
                    [Phase 6: Polish & Verification]
```

---

## Parallel Execution Opportunities

- **Phase 3 (US1)**: Tests `T007`, `T008`, and `T009` can be written in parallel.
- **Phase 4 (US2)**: Tests `T014`, `T015`, `T016`, and `T017` can be written in parallel. Frontend pages `T024`, navigation updates `T025`, and dashboard embed `T023` can be developed in parallel once `T022` is defined.
- **Phase 5 (US3)**: Tests `T027` and `T028` can run in parallel.
- **Phase 6 (Polish)**: `T031` can run in parallel with general test runs.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup (`T001`-`T002`)
2. Complete Phase 2: Foundational (`T003`-`T006`)
3. Complete Phase 3: User Story 1 (`T007`-`T013`)
4. **VALIDATE MVP**: Verify Gemini token save, test connection with mock/live API, masked display, and removal.

### Incremental Delivery

1. Setup + Foundational → Database schema and credentials vault ready.
2. User Story 1 → Token management functional and secured (MVP).
3. User Story 2 → Chatbot conversando nas 5 abas com contexto local anonimizado e histórico persistente.
4. User Story 3 → Gráficos calculados na hora e infográficos PNG com download e fixação no Dashboard.
5. Polish → Verificação completa de testes (`cargo test`, `npm test`, `npm run build`) e garantia de isolamento dos pacotes exportados.
