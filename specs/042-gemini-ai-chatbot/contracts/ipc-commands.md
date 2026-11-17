# IPC & API Contracts: Agente de IA Chatbot (Gemini) nas 5 Abas (`042-gemini-ai-chatbot`)

Todas as chamadas entre o frontend React e o núcleo Rust passam exclusivamente por `frontend/src/services/api.js` (Princípio VI da Constituição).

## 1. Gerenciamento do Token Gemini (`FR-001`, `FR-002`)

| Rota em `apiFetch` | Método | Comando Tauri (`invoke`) | Argumentos IPC | Retorno |
|--------------------|--------|--------------------------|----------------|---------|
| `/gemini/token` | `GET` | `gemini_token_status` | *(nenhum)* | `GeminiTokenStatusView { has_token, token_hint, model }` |
| `/gemini/token` | `POST` | `gemini_save_token` | `{ token: String, model: Option<String> }` | `GeminiTokenStatusView` |
| `/gemini/token` | `DELETE` | `gemini_remove_token` | *(nenhum)* | `()` (`null`) |
| `/gemini/token/test` | `POST` | `gemini_test_token` | *(nenhum)* | `GeminiTokenTestResult { valid, model, message }` |

---

## 2. Conversa, Geração de Gráficos e Imagens por Aba (`FR-003`..`FR-009`)

| Rota em `apiFetch` | Método | Comando Tauri (`invoke`) | Argumentos IPC | Retorno |
|--------------------|--------|--------------------------|----------------|---------|
| `/ai/chat?scope={scope}` | `GET` | `ai_list_messages` | `{ scope: String }` | `Vec<AiChatMessageRecord>` |
| `/ai/chat` | `POST` | `ai_send_message` | `{ payload: AskAiChatbotInput }` | `Vec<AiChatMessageRecord>` (histórico atualizado da aba com a pergunta do usuário e a resposta do assistente contendo texto, gráficos e imagem) |
| `/ai/chat?scope={scope}` | `DELETE` | `ai_clear_messages` | `{ scope: String }` | `()` (`null`) |

---

## 3. Páginas Dedicadas nas 5 Abas (`ROUTES` em `src-tauri/src/lib.rs`)

Além do painel integrado em `AnalyticsDashboard.jsx`, as seguintes 5 páginas Astro são adicionadas e registradas em `ROUTES`:

1. `/horizon/assistente` — Aba **Horizon** (`scope: "horizon-v2"`)
2. `/dashboard/assistente` — Aba **Horizon Legacy** (`scope: "horizon"`)
3. `/src/assistente` — Aba **SRC** (`scope: "src"`)
4. `/egressos/assistente` — Aba **Egressos** (`scope: "egressos"`)
5. `/egressos-dados/assistente` — Aba **Egressos — Dados** (`scope: "egressos-dados"`)
