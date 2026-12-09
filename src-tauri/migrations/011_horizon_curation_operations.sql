-- SEP-045 (Issue #5 — Curadoria como fonte de verdade 2/5):
-- Cria a tabela isolada `hv2_curation_operations` para registrar cada correção
-- do curador na aba Horizon v2, preservada entre reimportações de ZIP.

CREATE TABLE IF NOT EXISTS hv2_curation_operations (
    op_id TEXT PRIMARY KEY,
    op TEXT NOT NULL CHECK (op IN ('set_field', 'merge')),
    entity_type TEXT NOT NULL,
    horizon_id TEXT NOT NULL,
    target_route TEXT NOT NULL,
    field TEXT,
    old_value TEXT,
    new_value TEXT,
    old_raw_value TEXT,
    merged_horizon_ids_json TEXT,
    reason TEXT NOT NULL,
    author TEXT NOT NULL,
    created_at TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN (
            'pending',
            'sent',
            'applied',
            'already_matched',
            'conflict',
            'invalid',
            'missing_record',
            'superseded'
        )),
    report_outcome TEXT,
    report_reason TEXT,
    report_source_value TEXT,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_hv2_curation_ops_status
    ON hv2_curation_operations (status);

CREATE INDEX IF NOT EXISTS idx_hv2_curation_ops_entity_hid
    ON hv2_curation_operations (entity_type, horizon_id);

CREATE INDEX IF NOT EXISTS idx_hv2_curation_ops_created_at
    ON hv2_curation_operations (created_at);
