-- SEP-043: Tabela interna para gráficos cruzados e individuais fixados na 6ª aba
-- (Assistente Analítico Global / IA Global).
-- Estritamente local (`exported: false`) — jamais altera os pacotes canônicos exportados (SC-007).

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
