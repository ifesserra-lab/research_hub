# Phase 1 Data Model: Suporte Multi-Provedor de IA e 6ª Aba Analítica Global

**Feature**: `043-multi-ai-cross-tab` | **Date**: 2026-11-23

## 1. Cofre Local de Credenciais (`sync_config.json`, permissão `0600`)

Extensão retrocompatível de `SyncConfigFile` em `src-tauri/src/sync_domain.rs`:

```rust
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AiProviderSecretConfig {
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub custom_label: Option<String>,
}
```

Novos campos opcionais em `SyncConfigFile`:
- `active_ai_provider: Option<String>` — identificador global do provedor ativo (ex.: `"gemini"`, `"openai"`, `"anthropic"`, `"mistral"`, `"opencode"`, `"groq"`, `"deepseek"`, `"openrouter"`, `"xai"`, `"perplexity"`, `"ollama"`, `"lmstudio"`, `"custom"`).
- `ai_providers: BTreeMap<String, AiProviderSecretConfig>` — mapa de configurações por provedor.
- Campos legados preservados (`gemini_token`, `gemini_model`): lidos como fallback automático para `ai_providers["gemini"]` e mantidos sincronizados quando `"gemini"` for alterado, garantindo retrocompatibilidade total (`SC-002`).

### Projeção Segura para a UI (`AiProvidersStateView`)

Nenhuma `api_key` completa atravessa a fronteira IPC:

- `active_provider: Option<String>`
- `active_model: Option<String>`
- `providers: Vec<AiProviderProfileView>`:
  - `id: String`
  - `name: String`
  - `protocol: String` (`"gemini" | "anthropic" | "openai_compat"`)
  - `requires_api_key: bool`
  - `supports_native_image: bool`
  - `is_local: bool`
  - `configured: bool` (true se possui `api_key`, ou para provedores locais/personalizados se possui `base_url` e `model` salvos)
  - `token_hint: Option<String>` (apenas últimos 4 caracteres, ex.: `"••••abcd"`)
  - `model: String` (modelo configurado ou default do catálogo)
  - `default_models: Vec<String>` (lista de modelos sugeridos)
  - `base_url: String` (URL efetiva ou default do provedor)
  - `custom_label: Option<String>`

## 2. Catálogo Predefinido de Provedores (`PROVIDER_CATALOG`)

| `id` | Nome | Protocolo | Base URL Padrão | Modelo Padrão | Exige Chave | Imagem Nativa |
|------|------|-----------|-----------------|---------------|-------------|---------------|
| `gemini` | Google Gemini | `gemini` | `https://generativelanguage.googleapis.com/v1beta` | `gemini-3.8-flash` | Sim | Sim |
| `openai` | OpenAI (ChatGPT) | `openai_compat` | `https://api.openai.com/v1` | `gpt-4o-mini` | Sim | Sim |
| `anthropic` | Anthropic (Claude) | `anthropic` | `https://api.anthropic.com/v1` | `claude-3-5-sonnet-latest` | Sim | Não |
| `mistral` | Mistral AI | `openai_compat` | `https://api.mistral.ai/v1` | `mistral-large-latest` | Sim | Não |
| `opencode` | OpenCode Zen | `openai_compat` | `https://opencode.ai/zen/v1` | `gpt-5-nano` | Sim | Não |
| `groq` | Groq | `openai_compat` | `https://api.groq.com/openai/v1` | `llama-3.3-70b-versatile` | Sim | Não |
| `deepseek` | DeepSeek | `openai_compat` | `https://api.deepseek.com/v1` | `deepseek-chat` | Sim | Não |
| `openrouter` | OpenRouter | `openai_compat` | `https://openrouter.ai/api/v1` | `openai/gpt-4o-mini` | Sim | Não |
| `xai` | xAI (Grok) | `openai_compat` | `https://api.x.ai/v1` | `grok-2-latest` | Sim | Não |
| `perplexity` | Perplexity | `openai_compat` | `https://api.perplexity.ai` | `sonar` | Sim | Não |
| `ollama` | Ollama (Local) | `openai_compat` | `http://localhost:11434/v1` | `llama3.2` | Não | Não |
| `lmstudio` | LM Studio (Local) | `openai_compat` | `http://localhost:1234/v1` | `local-model` | Não | Não |
| `custom` | Provedor Personalizado | `openai_compat` | `""` (informado pelo usuário) | `""` (informado pelo usuário) | Não (opcional) | Não |

## 3. Banco de Dados Local (`hub.db` — 41 tabelas)

### 3.1 Reuso de `ai_chat_messages` (Migração `008`)

- `VALID_SCOPES` expandido para incluir `"global"`:
  `["horizon-v2", "horizon", "src", "egressos", "egressos-dados", "global"]`
- As mensagens da 6ª aba são gravadas com `scope = 'global'`, mantendo isolamento total das 5 abas de dados e preservando a flag `exported: false`.

### 3.2 Nova Tabela `global_pinned_charts` (Migração `009_global_pinned_charts.sql`)

Estritamente interna (`exported: false`) — jamais incluída nos pacotes exportados de nenhuma das 5 abas.

```sql
CREATE TABLE IF NOT EXISTS global_pinned_charts (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    title           TEXT NOT NULL,
    subtitle        TEXT,
    kind            TEXT NOT NULL DEFAULT 'grouped_bar',
    source_scopes   TEXT NOT NULL DEFAULT '[]',
    cross_dimension TEXT,
    chart_json      TEXT NOT NULL,
    image_data_url  TEXT,
    created_at      TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_global_pinned_charts_created
    ON global_pinned_charts (created_at DESC, id DESC);
```

## 4. Estruturas de Gráfico Cruzado (`CrossTabChartPayload`)

Extensão retrocompatível de `GeneratedChartPayload` em `src-tauri/src/ai_chatbot.rs`:

- Campos existentes preservados: `title`, `subtitle`, `kind` (`"bar" | "column" | "donut" | "grouped_bar"`), `entity`, `group_by`, `metric`, `metric_field`, `filter_spec`, `items: Vec<ChartItem>`, `image_data_url`.
- Novos campos opcionais (default vazio para gráficos de aba única):
  - `source_scopes: Vec<String>` — abas de origem (ex.: `["horizon-v2", "src"]`)
  - `cross_dimension: Option<String>` — dimensão de cruzamento (ex.: `"campus"`, `"ano"`, `"curso"`, `"resumo_abas"`)
  - `categories: Vec<String>` — rótulos no eixo comum (ex.: `["Serra", "Vitória", "Cariacica"]`)
  - `series: Vec<CrossTabSeries>` — cada série tem `{ scope: String, label: String, color: Option<String>, values: Vec<usize> }`

### Regras de Validação e Transições de Estado

1. **Remoção do provedor ativo**: ao remover a credencial do `active_ai_provider`, o sistema promove automaticamente o primeiro outro provedor configurado (em ordem do catálogo) ou define `active_ai_provider = None`.
2. **Escopo da 6ª aba**: se `selected_scopes` vier vazio, usa automaticamente todas as 5 abas (`["horizon-v2", "horizon", "src", "egressos", "egressos-dados"]`); escopos inválidos são rejeitados com `AppError::Validation`.
3. **Limpar conversa na 6ª aba**: apaga apenas linhas de `ai_chat_messages WHERE scope = 'global'`, mantendo intactas `global_pinned_charts` e as mensagens das 5 abas individuais.
4. **Proteção de PII**: qualquer tabela/coluna sensível de `src` (CPF, e-mail) ou `egressos-dados` (tabelas PII) é filtrada antes de compor o prompt enviado a qualquer provedor externo.
