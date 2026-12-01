-- SEP-042: Histórico de mensagens do Chatbot de IA (Gemini) nas 5 abas
-- (Horizon, Horizon Legacy, SRC, Egressos e Egressos — Dados).
-- Estritamente local (`exported: false`) — jamais incluído nos pacotes exportados (SC-004).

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
