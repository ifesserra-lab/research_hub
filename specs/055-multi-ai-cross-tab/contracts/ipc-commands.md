# Phase 1 Contracts: IPC Commands & Frontend API Routes

**Feature**: `043-multi-ai-cross-tab` | **Date**: 2026-11-23

Toda comunicação JS→Rust passa exclusivamente por `frontend/src/services/api.js` (Princípio VI da Constituição).

## 1. Gestão Multi-Provedor de IA

| Rota `apiFetch` (`api.js`) | Comando Tauri (`commands.rs`) | Entrada | Saída |
|----------------------------|-------------------------------|---------|-------|
| `GET /ai/providers` | `ai_providers_status` | — | `AiProvidersStateView` (provedor ativo + lista de perfis com `token_hint`, sem chaves completas) |
| `POST /ai/providers/save` | `ai_provider_save` | `{ provider_id, api_key?, model?, base_url?, custom_label?, set_active?: bool }` | `AiProvidersStateView` |
| `POST /ai/providers/active` | `ai_provider_set_active` | `{ provider_id, model? }` | `AiProvidersStateView` |
| `POST /ai/providers/test` | `ai_provider_test` | `{ provider_id, api_key?, model?, base_url? }` | `{ ok: bool, provider_id, model, message }` |
| `DELETE /ai/providers/:providerId` | `ai_provider_remove` | `{ provider_id }` | `AiProvidersStateView` |

**Retrocompatibilidade preservada**:
- `GET /gemini/token`, `POST /gemini/token`, `POST /gemini/token/test`, `DELETE /gemini/token` (`gemini_token_status`, `gemini_save_token`, `gemini_test_token`, `gemini_remove_token`) continuam funcionando normalmente, delegando para o provedor `"gemini"` na camada unificada.

## 2. Chat Global & Status Multi-Aba (6ª Aba)

| Rota `apiFetch` (`api.js`) | Comando Tauri (`commands.rs`) | Entrada | Saída |
|----------------------------|-------------------------------|---------|-------|
| `GET /ai/global/overview` | `ai_global_overview` | — | `GlobalWorkspacesOverview` (`workspaces: Vec<WorkspaceOverviewItem>`, `active_count`, `total_records`) |
| `GET /ai/chat/global` | `ai_list_messages` | `{ scope: "global" }` | `Vec<AiChatMessageRecord>` |
| `POST /ai/chat/global` | `ai_send_global_message` | `{ message, selected_scopes?: Vec<String>, generate_image?: bool }` | `Vec<AiChatMessageRecord>` |
| `DELETE /ai/chat/global` | `ai_clear_messages` | `{ scope: "global" }` | `{ ok: true }` |

**Nota sobre as 5 abas individuais**:
- `POST /ai/chat/:scope` (`ai_send_message`) passa a utilizar o **provedor e modelo ativo global** (`active_ai_provider`) em vez de chamar exclusivamente o Google Gemini.

## 3. Painel de Gráficos Fixados da 6ª Aba (`📊 Gráficos Fixados`)

| Rota `apiFetch` (`api.js`) | Comando Tauri (`commands.rs`) | Entrada | Saída |
|----------------------------|-------------------------------|---------|-------|
| `GET /ai/global/charts` | `ai_list_global_pinned_charts` | — | `Vec<GlobalPinnedChartRecord>` |
| `POST /ai/global/charts` | `ai_pin_global_chart` | `{ title, subtitle?, kind, source_scopes, cross_dimension?, chart: GeneratedChartPayload, image_data_url? }` | `GlobalPinnedChartRecord` |
| `DELETE /ai/global/charts/:id` | `ai_delete_global_pinned_chart` | `{ id: i64 }` | `{ ok: true }` |

## 4. Rotas de Navegação Astro (Novas)

Registradas em `frontend/src/pages/` e verificadas em `ROUTES` (`src-tauri/src/lib.rs`, passando de 46 para 48 rotas):
- `/ia-global` — Sub-visão **"💬 Chat Global"** da 6ª aba
- `/ia-global/graficos` — Sub-visão **"📊 Gráficos Fixados"** da 6ª aba
