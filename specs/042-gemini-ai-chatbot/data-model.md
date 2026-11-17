# Data Model: Agente de IA Chatbot (Gemini) nas 5 Abas (`042-gemini-ai-chatbot`)

## 1. Configuração Segura do Token Gemini (`sync_config.json`)

Estende `SyncConfigFile` em `src-tauri/src/sync_domain.rs` (protegido com permissão `0600` no diretório de dados da aplicação):

```rust
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SyncConfigFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gemini_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gemini_model: Option<String>,
    #[serde(default)]
    pub projects: HashMap<String, ProjectSyncConfig>,
}
```

### Visão Pública para o Frontend (`GeminiTokenStatusView`)

Nunca expõe `gemini_token` completo — retorna apenas se existe chave salva e os últimos 4 caracteres (`token_hint`):

```rust
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GeminiTokenStatusView {
    pub has_token: bool,
    pub token_hint: Option<String>,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GeminiTokenTestResult {
    pub valid: bool,
    pub model: String,
    pub message: String,
}
```

---

## 2. Histórico de Conversas por Aba (`008_ai_chat_messages.sql`)

Migração SQLite `src-tauri/migrations/008_ai_chat_messages.sql` (tabela interna da aplicação, nunca incluída nos exports ZIP/JSON):

```sql
CREATE TABLE IF NOT EXISTS ai_chat_messages (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    scope           TEXT NOT NULL,
    role            TEXT NOT NULL,
    content         TEXT NOT NULL,
    charts_json     TEXT NOT NULL DEFAULT '[]',
    image_data_url  TEXT,
    created_at      TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_ai_chat_messages_scope
    ON ai_chat_messages (scope, id ASC);
```

### Regras de Validação (`ai_chat_messages`)

- `scope`: deve pertencer a `["horizon-v2", "horizon", "src", "egressos", "egressos-dados"]`.
- `role`: `"user"` ou `"assistant"`.
- `content`: texto em Markdown da pergunta ou da resposta analítica.
- `charts_json`: array JSON de objetos `GeneratedChartPayload` (contendo tanto a seção renderizável `ChartSection` quanto os parâmetros `entity`, `group_by`, `metric`, `metric_field`, `kind`, `filter_spec` para permitir **"📌 Fixar no Dashboard"** com 1 clique).
- `image_data_url`: string opcional `data:image/svg+xml;base64,...` ou `data:image/png;base64,...` representando a imagem/infográfico gerada para a mensagem.

---

## 3. Estruturas de Troca do Chatbot (`src-tauri/src/ai_chatbot.rs`)

```rust
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GeneratedChartPayload {
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: String,          // "bar" | "donut" | "columns"
    pub entity: String,        // tabela/arquivo da aba ativa
    pub group_by: String,      // coluna de agrupamento
    pub metric: String,        // "count" | "sum"
    pub metric_field: Option<String>,
    pub filter_spec: FilterSpec,
    pub items: Vec<ChartItem>, // calculados diretamente sobre o SQLite local
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AiChatMessageRecord {
    pub id: i64,
    pub scope: String,
    pub role: String,
    pub content: String,
    pub charts: Vec<GeneratedChartPayload>,
    pub image_data_url: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AskAiChatbotInput {
    pub scope: String,
    pub message: String,
    #[serde(default)]
    pub generate_image: bool,
}
```
