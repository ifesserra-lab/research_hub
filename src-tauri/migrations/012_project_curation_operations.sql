-- SEP-054 / Issue #17: Curation operations log for `src` (extensoes) and `egressos_dados`.
CREATE TABLE IF NOT EXISTS project_curation_operations (
    op_id               TEXT PRIMARY KEY,
    project             TEXT NOT NULL,
    op                  TEXT NOT NULL DEFAULT 'set_field',
    record_id           TEXT NOT NULL,
    processo            TEXT,
    file_key            TEXT,
    section_key         TEXT,
    field               TEXT NOT NULL,
    old_value           TEXT,
    new_value           TEXT NOT NULL,
    old_raw_value       TEXT,
    reason              TEXT NOT NULL,
    author              TEXT NOT NULL,
    created_at          TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'pending',
    report_outcome      TEXT,
    report_reason       TEXT,
    report_source_value TEXT,
    updated_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_proj_curation_project_status
    ON project_curation_operations (project, status, created_at);

CREATE INDEX IF NOT EXISTS idx_proj_curation_record_field
    ON project_curation_operations (project, record_id, field, status);
