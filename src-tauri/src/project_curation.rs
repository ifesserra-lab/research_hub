//! Curation operations log, contract validation, JSON serialization, and
//! report reconciliation for `src` (`extensoes`) and `egressos_dados` (SEP-054 / Issue #17).

use crate::crud::Record;
use crate::curation_domain::{
    detect_pii_in_text, sanitize_public_author, SkippedCurationOperation,
};
use crate::error::AppError;
use crate::src_domain;
use rusqlite::{params, types::Value as SqlValue, Connection, OptionalExtension};
use serde_json::{Map, Value as Json};
use std::collections::{BTreeMap, HashSet};

pub const SRC_ACCEPTED_FIELDS: &[&str] = &[
    "Campus",
    "Coordenador(a)",
    "Natureza",
    "Tipo ação",
    "Grande área conhecimento",
    "Área temática principal",
];

pub const EGRESSOS_DADOS_ACCEPTED_FIELDS: &[&str] =
    &["cargo_atual", "empresa_atual", "local_atual"];

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ProjectCurationOperation {
    pub op_id: String,
    pub project: String,
    pub op: String,
    pub record_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_key: Option<String>,
    pub field: String,
    pub old_value: Option<String>,
    pub new_value: String,
    pub reason: String,
    pub author: String,
    pub created_at: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_outcome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_source_value: Option<String>,
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectCurationStatusCounts {
    pub total: usize,
    pub pending: usize,
    pub sent: usize,
    pub pending_removal: usize,
    pub applied: usize,
    pub already_matched: usize,
    pub conflict: usize,
    pub superseded: usize,
    pub invalid: usize,
    pub missing_record: usize,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ProjectCurationOperationsList {
    pub items: Vec<ProjectCurationOperation>,
    pub counts: ProjectCurationStatusCounts,
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectReportReconcileSummary {
    pub report_present: bool,
    pub updated: usize,
    pub applied: usize,
    pub already_matched: usize,
    pub conflict: usize,
    pub superseded: usize,
    pub invalid: usize,
    pub missing_record: usize,
    pub reapplied: usize,
    pub reapply_skipped: usize,
}

fn ensure_supported_project(project: &str) -> Result<(), AppError> {
    if matches!(project, "src" | "egressos_dados") {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "Projeto de curadoria inválido: '{project}' (esperado: 'src' ou 'egressos_dados')."
        )))
    }
}

fn now_utc_iso8601(conn: &Connection) -> Result<String, AppError> {
    let ts: String = conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
        [],
        |r| r.get(0),
    )?;
    Ok(ts)
}

fn new_uuid_v4(conn: &Connection) -> Result<String, AppError> {
    let u: String = conn.query_row(
        "SELECT lower(\
            hex(randomblob(4)) || '-' || \
            hex(randomblob(2)) || '-4' || \
            substr(hex(randomblob(2)), 2) || '-' || \
            substr('89ab', (abs(random()) % 4) + 1, 1) || \
            substr(hex(randomblob(2)), 2) || '-' || \
            hex(randomblob(6))\
        )",
        [],
        |r| r.get(0),
    )?;
    Ok(u)
}

fn is_valid_uuid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, &b) in bytes.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn is_valid_iso8601_with_tz(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 20 || !t.contains('T') {
        return false;
    }
    let has_z = t.ends_with('Z');
    let has_offset = if t.len() >= 6 {
        let tail = &t[t.len() - 6..];
        (tail.starts_with('+') || tail.starts_with('-'))
            && tail.as_bytes()[3] == b':'
            && tail[1..3].bytes().all(|b| b.is_ascii_digit())
            && tail[4..6].bytes().all(|b| b.is_ascii_digit())
    } else {
        false
    };
    if !has_z && !has_offset {
        return false;
    }
    let date_part = &t[..10];
    let b = date_part.as_bytes();
    b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[4] == b'-'
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[7] == b'-'
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}

fn row_to_op(r: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectCurationOperation> {
    Ok(ProjectCurationOperation {
        op_id: r.get(0)?,
        project: r.get(1)?,
        op: r.get(2)?,
        record_id: r.get(3)?,
        processo: r.get(4)?,
        file_key: r.get(5)?,
        section_key: r.get(6)?,
        field: r.get(7)?,
        old_value: r.get(8)?,
        new_value: r.get(9)?,
        reason: r.get(10)?,
        author: r.get(11)?,
        created_at: r.get(12)?,
        status: r.get(13)?,
        report_outcome: r.get(14)?,
        report_reason: r.get(15)?,
        report_source_value: r.get(16)?,
    })
}

pub fn list_project_operations(
    conn: &Connection,
    project: &str,
    status_filter: Option<&str>,
) -> Result<ProjectCurationOperationsList, AppError> {
    ensure_supported_project(project)?;
    let mut counts = ProjectCurationStatusCounts::default();
    {
        let mut stmt = conn.prepare(
            "SELECT status, COUNT(*) FROM project_curation_operations WHERE project = ?1 GROUP BY status",
        )?;
        let rows = stmt.query_map([project], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (st, n) = row?;
            let n = n as usize;
            counts.total += n;
            match st.as_str() {
                "pending" => counts.pending += n,
                "sent" => counts.sent += n,
                "pending_removal" => counts.pending_removal += n,
                "applied" => counts.applied += n,
                "already_matched" => counts.already_matched += n,
                "conflict" => counts.conflict += n,
                "superseded" => counts.superseded += n,
                "invalid" => counts.invalid += n,
                "missing_record" => counts.missing_record += n,
                _ => {}
            }
        }
    }

    let filter = status_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");

    let (sql, bind): (String, Vec<SqlValue>) = if let Some(st) = filter {
        (
            "SELECT op_id, project, op, record_id, processo, file_key, section_key, field, \
                    old_value, new_value, reason, author, created_at, status, \
                    report_outcome, report_reason, report_source_value \
             FROM project_curation_operations \
             WHERE project = ?1 AND status = ?2 \
             ORDER BY created_at DESC, rowid DESC"
                .to_string(),
            vec![
                SqlValue::Text(project.to_string()),
                SqlValue::Text(st.to_string()),
            ],
        )
    } else {
        (
            "SELECT op_id, project, op, record_id, processo, file_key, section_key, field, \
                    old_value, new_value, reason, author, created_at, status, \
                    report_outcome, report_reason, report_source_value \
             FROM project_curation_operations \
             WHERE project = ?1 \
             ORDER BY created_at DESC, rowid DESC"
                .to_string(),
            vec![SqlValue::Text(project.to_string())],
        )
    };

    let mut stmt = conn.prepare(&sql)?;
    let items = stmt
        .query_map(rusqlite::params_from_iter(bind), row_to_op)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(ProjectCurationOperationsList { items, counts })
}

pub fn load_project_operations_chronological(
    conn: &Connection,
    project: &str,
) -> Result<Vec<ProjectCurationOperation>, AppError> {
    ensure_supported_project(project)?;
    let mut stmt = conn.prepare(
        "SELECT op_id, project, op, record_id, processo, file_key, section_key, field, \
                old_value, new_value, reason, author, created_at, status, \
                report_outcome, report_reason, report_source_value \
         FROM project_curation_operations \
         WHERE project = ?1 \
         ORDER BY created_at ASC, op_id ASC",
    )?;
    let items = stmt
        .query_map([project], row_to_op)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(items)
}

pub fn mark_project_operations_sent(
    conn: &mut Connection,
    project: &str,
    op_ids: &[String],
) -> Result<usize, AppError> {
    ensure_supported_project(project)?;
    if op_ids.is_empty() {
        return Ok(0);
    }
    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;
    let mut updated = 0usize;
    for op_id in op_ids {
        updated += tx.execute(
            "UPDATE project_curation_operations SET status = 'sent', updated_at = ?1 \
             WHERE project = ?2 AND op_id = ?3 AND status = 'pending'",
            params![now, project, op_id],
        )?;
    }
    tx.commit()?;
    Ok(updated)
}

pub fn delete_project_operations_by_ids(
    conn: &mut Connection,
    project: &str,
    op_ids: &[String],
) -> Result<usize, AppError> {
    ensure_supported_project(project)?;
    if op_ids.is_empty() {
        return Ok(0);
    }
    let tx = conn.transaction()?;
    let mut deleted = 0usize;
    for op_id in op_ids {
        deleted += tx.execute(
            "DELETE FROM project_curation_operations WHERE project = ?1 AND op_id = ?2",
            params![project, op_id],
        )?;
    }
    tx.commit()?;
    Ok(deleted)
}

pub fn mark_operation_pending_removal(
    conn: &mut Connection,
    project: &str,
    op_id: &str,
) -> Result<(), AppError> {
    if project != "egressos_dados" {
        return Err(AppError::Validation(
            "Remoção em lote no próximo envio é suportada apenas para egressos_dados.".into(),
        ));
    }
    let current_status: Option<String> = conn
        .query_row(
            "SELECT status FROM project_curation_operations WHERE project = ?1 AND op_id = ?2",
            params![project, op_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(st) = current_status else {
        return Err(AppError::NotFound);
    };
    if !matches!(st.as_str(), "sent" | "applied" | "conflict") {
        return Err(AppError::Validation(format!(
            "Apenas operações enviadas/aplicadas podem ser marcadas para remoção (status atual: '{st}')."
        )));
    }
    let now = now_utc_iso8601(conn)?;
    conn.execute(
        "UPDATE project_curation_operations SET status = 'pending_removal', updated_at = ?1 \
         WHERE project = ?2 AND op_id = ?3",
        params![now, project, op_id],
    )?;
    Ok(())
}

pub fn undo_or_discard_project_operation(
    conn: &mut Connection,
    project: &str,
    op_id: &str,
) -> Result<(), AppError> {
    ensure_supported_project(project)?;
    let row: Option<(String, String, String, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT status, record_id, field, old_raw_value, old_value \
             FROM project_curation_operations WHERE project = ?1 AND op_id = ?2",
            params![project, op_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;

    let Some((status, record_id, field, old_raw_value, old_value)) = row else {
        return Err(AppError::NotFound);
    };

    if status == "pending_removal" {
        let now = now_utc_iso8601(conn)?;
        conn.execute(
            "UPDATE project_curation_operations SET status = 'sent', updated_at = ?1 \
             WHERE project = ?2 AND op_id = ?3",
            params![now, project, op_id],
        )?;
        return Ok(());
    }

    if status != "pending" && status != "invalid" {
        return Err(AppError::Validation(format!(
            "Apenas operações pendentes ou inválidas podem ser removidas (status atual: '{status}')."
        )));
    }

    let tx = conn.transaction()?;
    if status == "pending" {
        let restore = old_raw_value.or(old_value);
        if project == "src" {
            let acao_db_id: Option<(i64, String)> = tx
                .query_row(
                    "SELECT id, raw_json FROM src_acoes WHERE acao_id = ?1 LIMIT 1",
                    [&record_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((db_id, raw_str)) = acao_db_id {
                let _ = apply_src_label_value(&tx, db_id, &raw_str, &field, restore);
            }
        } else if project == "egressos_dados" {
            let mut stmt = tx.prepare(
                "SELECT id, raw_json FROM egressos_dados_rows WHERE record_key = ?1",
            )?;
            let matches: Vec<(i64, String)> = stmt
                .query_map([&record_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);
            for (row_id, raw_str) in matches {
                if let Ok(mut obj) = serde_json::from_str::<Map<String, Json>>(&raw_str) {
                    if obj.contains_key(&field) || restore.is_some() {
                        match &restore {
                            Some(s) => {
                                obj.insert(field.clone(), Json::String(s.clone()));
                            }
                            None => {
                                obj.remove(&field);
                            }
                        }
                        let updated_raw = Json::Object(obj).to_string();
                        tx.execute(
                            "UPDATE egressos_dados_rows SET raw_json = ?1 WHERE id = ?2",
                            params![updated_raw, row_id],
                        )?;
                    }
                }
            }
        }
    }

    tx.execute(
        "DELETE FROM project_curation_operations WHERE project = ?1 AND op_id = ?2",
        params![project, op_id],
    )?;
    tx.commit()?;
    Ok(())
}

// =========================================================================
// SRC (`extensoes`) curation domain
// =========================================================================

fn canonical_src_field_label(key: &str) -> Option<&'static str> {
    match key {
        "campus" | "Campus" => Some("Campus"),
        "coordenador" | "Coordenador(a)" => Some("Coordenador(a)"),
        "natureza" | "Natureza" => Some("Natureza"),
        "tipo" | "Tipo ação" => Some("Tipo ação"),
        "grande_area" | "Grande área conhecimento" => Some("Grande área conhecimento"),
        "area_tematica" | "Área temática principal" => Some("Área temática principal"),
        _ => None,
    }
}

fn src_domain_key_for_label(label: &str) -> Option<&'static str> {
    match label {
        "Campus" => Some("campus"),
        "Coordenador(a)" => Some("coordenador"),
        "Natureza" => Some("natureza"),
        "Tipo ação" => Some("tipo"),
        _ => None,
    }
}

fn apply_src_label_value(
    conn: &Connection,
    db_id: i64,
    current_raw: &str,
    label: &str,
    value: Option<String>,
) -> Result<(), AppError> {
    if let Some(domain_key) = src_domain_key_for_label(label) {
        let mut payload = Record::new();
        payload.insert(
            domain_key.to_string(),
            match value {
                Some(s) if !s.is_empty() => Json::String(s),
                _ => Json::Null,
            },
        );
        return src_domain::update_acao(conn, db_id, &payload);
    }
    let mut raw: Map<String, Json> = serde_json::from_str(current_raw)?;
    match value {
        Some(s) if !s.is_empty() => {
            raw.insert(label.to_string(), Json::String(s));
        }
        _ => {
            raw.shift_remove(label);
        }
    }
    conn.execute(
        "UPDATE src_acoes SET raw_json = ?1 WHERE id = ?2",
        params![Json::Object(raw).to_string(), db_id],
    )?;
    Ok(())
}

fn sanitize_src_old_value(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.to_ascii_lowercase().contains("(inferida)"))
}

fn json_to_clean_opt(v: &Json) -> Option<String> {
    match v {
        Json::Null => None,
        Json::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        other => {
            let t = other.to_string();
            let trimmed = t.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
    }
}

fn is_valid_src_coordenador_name(val: &str) -> bool {
    let trimmed = val.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() < 2 {
        return false;
    }
    trimmed
        .chars()
        .all(|c| c.is_alphabetic() || matches!(c, ' ' | '.' | '\'' | '-'))
}

/// Apply an edit on `src_acoes`, updating local SQLite and recording/consolidating
/// `pending` `set_field` operations ONLY for the 6 accepted `extensoes` fields.
pub fn apply_src_acao_edit_with_curation(
    conn: &mut Connection,
    id: i64,
    payload: &Record,
    reason: &str,
    author: &str,
) -> Result<(), AppError> {
    let (acao_id, processo, current_raw): (String, Option<String>, String) = conn
        .query_row(
            "SELECT acao_id, processo, raw_json FROM src_acoes WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| AppError::NotFound)?;
    let raw_obj: Map<String, Json> = serde_json::from_str(&current_raw)?;

    let mut clean_payload = Record::new();
    let mut extra_raw_labels: Vec<(&'static str, Json)> = Vec::new();
    let mut etl_changes: Vec<(&'static str, Option<String>, Option<String>, Option<String>)> =
        Vec::new();

    for (k, v) in payload {
        if k == "_curation_reason" {
            continue;
        }
        if let Some(canon_label) = canonical_src_field_label(k) {
            if let Some(domain_key) = src_domain_key_for_label(canon_label) {
                clean_payload.insert(domain_key.to_string(), v.clone());
            } else {
                extra_raw_labels.push((canon_label, v.clone()));
            }
            let old_raw = raw_obj.get(canon_label).and_then(json_to_clean_opt);
            let new_val = json_to_clean_opt(v);
            if old_raw != new_val {
                let old_sanitized = sanitize_src_old_value(old_raw.clone());
                etl_changes.push((canon_label, old_sanitized, new_val, old_raw));
            }
        } else {
            clean_payload.insert(k.clone(), v.clone());
        }
    }

    let apply_local = |c: &Connection| -> Result<(), AppError> {
        if !clean_payload.is_empty() {
            src_domain::update_acao(c, id, &clean_payload)?;
        }
        if !extra_raw_labels.is_empty() {
            let latest_raw: String = c.query_row(
                "SELECT raw_json FROM src_acoes WHERE id = ?1",
                [id],
                |r| r.get(0),
            )?;
            let mut obj: Map<String, Json> = serde_json::from_str(&latest_raw)?;
            for (lbl, val) in &extra_raw_labels {
                match json_to_clean_opt(val) {
                    Some(s) => {
                        obj.insert((*lbl).to_string(), Json::String(s));
                    }
                    None => {
                        obj.shift_remove(*lbl);
                    }
                }
            }
            c.execute(
                "UPDATE src_acoes SET raw_json = ?1 WHERE id = ?2",
                params![Json::Object(obj).to_string(), id],
            )?;
        }
        Ok(())
    };

    if etl_changes.is_empty() {
        return apply_local(conn);
    }

    let reason_trimmed = reason.trim();
    if reason_trimmed.is_empty() {
        return Err(AppError::Validation(
            "O motivo da correção (reason) é obrigatório.".into(),
        ));
    }

    let processo_val = processo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(format!(
                "A ação #{acao_id} não possui 'Processo nº' associado para curadoria."
            ))
        })?
        .to_string();

    if acao_id.trim().is_empty()
        || acao_id.len() > 7
        || !acao_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(AppError::Validation(format!(
            "acao_id inválido para curadoria do SRC: '{acao_id}'."
        )));
    }

    let author_val_str = sanitize_public_author(author);
    let author_val = author_val_str.as_str();

    apply_local(conn)?;

    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;

    for (field, old_val, new_val_opt, old_raw) in etl_changes {
        let existing: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT op_id, old_value FROM project_curation_operations \
                 WHERE project = 'src' AND record_id = ?1 AND field = ?2 AND status = 'pending' LIMIT 1",
                params![acao_id, field],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let is_revert = matches!(&existing, Some((_, ov)) if *ov == new_val_opt);
        let new_val = match new_val_opt {
            Some(s) if !s.trim().is_empty() => s,
            _ if is_revert => {
                if let Some((op_id, _)) = existing {
                    tx.execute(
                        "DELETE FROM project_curation_operations WHERE op_id = ?1",
                        [op_id],
                    )?;
                }
                continue;
            }
            _ => {
                return Err(AppError::Validation(format!(
                    "O campo '{field}' não pode ficar vazio em uma operação de curadoria do SRC."
                )));
            }
        };

        if let Some((existing_op_id, existing_old_val)) = existing {
            if Some(new_val.clone()) == existing_old_val {
                tx.execute(
                    "DELETE FROM project_curation_operations WHERE op_id = ?1",
                    [existing_op_id],
                )?;
            } else {
                tx.execute(
                    "UPDATE project_curation_operations \
                     SET new_value = ?1, reason = ?2, author = ?3, created_at = ?4, updated_at = ?4 \
                     WHERE op_id = ?5",
                    params![new_val, reason_trimmed, author_val, now, existing_op_id],
                )?;
            }
        } else {
            let op_id = new_uuid_v4(&tx)?;
            tx.execute(
                "INSERT INTO project_curation_operations \
                 (op_id, project, op, record_id, processo, field, old_value, new_value, \
                  old_raw_value, reason, author, created_at, status, updated_at) \
                 VALUES (?1, 'src', 'set_field', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'pending', ?10)",
                params![
                    op_id,
                    acao_id,
                    processo_val,
                    field,
                    old_val,
                    new_val,
                    old_raw,
                    reason_trimmed,
                    author_val,
                    now,
                ],
            )?;
        }
    }

    tx.commit()?;
    Ok(())
}

fn src_field_values_in_db(conn: &Connection, field: &str) -> Result<Option<HashSet<String>>, AppError> {
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM src_acoes", [], |r| r.get(0))?;
    if total == 0 {
        return Ok(None);
    }
    let mut stmt = conn.prepare("SELECT raw_json FROM src_acoes")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut values = HashSet::new();
    for raw_res in rows {
        let raw_str = raw_res?;
        if let Ok(obj) = serde_json::from_str::<Map<String, Json>>(&raw_str) {
            if let Some(val) = obj.get(field).and_then(json_to_clean_opt) {
                if !val.to_ascii_lowercase().contains("(inferida)") {
                    values.insert(val);
                }
            }
        }
    }
    Ok(Some(values))
}

pub fn validate_src_operation(conn: &Connection, op: &ProjectCurationOperation) -> Result<(), AppError> {
    if !is_valid_uuid(op.op_id.trim()) {
        return Err(AppError::Validation(format!(
            "op_id inválido (esperado UUID): '{}'.",
            op.op_id
        )));
    }
    if op.op != "set_field" {
        return Err(AppError::Validation(format!(
            "Tipo de operação inválido para extensoes: '{}'.",
            op.op
        )));
    }
    let acao_id = op.record_id.trim();
    if acao_id.is_empty() || acao_id.len() > 7 || !acao_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::Validation(format!(
            "acao_id inválido ('{acao_id}'): deve conter apenas dígitos (1 a 7)."
        )));
    }
    let processo = op
        .processo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(format!("Operação '{}' sem 'processo'.", op.op_id))
        })?;
    if !SRC_ACCEPTED_FIELDS.contains(&op.field.as_str()) {
        return Err(AppError::Validation(format!(
            "Campo '{}' não aceito pelo contrato do extensoes.",
            op.field
        )));
    }
    if op.new_value.trim().is_empty() {
        return Err(AppError::Validation("new_value não pode ficar vazio.".into()));
    }
    if op.reason.trim().is_empty() {
        return Err(AppError::Validation("reason é obrigatório.".into()));
    }
    if op.author.trim().is_empty() {
        return Err(AppError::Validation("author é obrigatório.".into()));
    }
    if !is_valid_iso8601_with_tz(&op.created_at) {
        return Err(AppError::Validation(format!(
            "created_at inválido (esperado ISO 8601 com fuso): '{}'.",
            op.created_at
        )));
    }

    // Check 500-char limit across all text values
    let texts = [
        ("acao_id", acao_id),
        ("processo", processo),
        ("field", op.field.as_str()),
        ("new_value", op.new_value.as_str()),
        ("reason", op.reason.as_str()),
        ("author", op.author.as_str()),
        ("created_at", op.created_at.as_str()),
    ];
    for (k, v) in texts {
        if v.chars().count() > 500 {
            return Err(AppError::Validation(format!(
                "O campo '{k}' excede o limite de 500 caracteres do extensoes."
            )));
        }
    }
    if let Some(ov) = op.old_value.as_deref() {
        if ov.chars().count() > 500 {
            return Err(AppError::Validation(
                "old_value excede o limite de 500 caracteres.".into(),
            ));
        }
        if ov.to_ascii_lowercase().contains("(inferida)") {
            return Err(AppError::Validation(
                "old_value não pode conter a categoria '(inferida)'.".into(),
            ));
        }
    }

    // LGPD barrier on reason and author
    if let Some(kind) = detect_pii_in_text(&op.reason) {
        return Err(AppError::Validation(format!(
            "Operação '{}' bloqueada pela barreira LGPD: possível {kind} em reason.",
            op.op_id
        )));
    }
    if let Some(kind) = detect_pii_in_text(&op.author) {
        return Err(AppError::Validation(format!(
            "Operação '{}' bloqueada pela barreira LGPD: possível {kind} em author.",
            op.op_id
        )));
    }

    // Verify processo matches local src_acoes if action exists locally
    let db_processo: Option<Option<String>> = conn
        .query_row(
            "SELECT processo FROM src_acoes WHERE acao_id = ?1 LIMIT 1",
            [acao_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(Some(p)) = db_processo {
        if p.trim() != processo {
            return Err(AppError::Validation(format!(
                "processo divergente para ação {acao_id}: esperado '{}', informado '{processo}'.",
                p.trim()
            )));
        }
    }

    // Field-specific new_value validation
    if op.field == "Coordenador(a)" {
        if !is_valid_src_coordenador_name(&op.new_value) {
            return Err(AppError::Validation(
                "new_value em 'Coordenador(a)' deve conter nome e sobrenome apenas com letras, espaço, '.', '\\'' e '-'."
                    .into(),
            ));
        }
    } else if let Some(allowed) = src_field_values_in_db(conn, &op.field)? {
        if !allowed.contains(op.new_value.trim()) {
            return Err(AppError::Validation(format!(
                "new_value '{}' não existe no SRC local para o campo '{}'.",
                op.new_value, op.field
            )));
        }
    }

    Ok(())
}

pub fn partition_src_pending_for_upload(
    conn: &Connection,
    local_ops: &[ProjectCurationOperation],
) -> (Vec<ProjectCurationOperation>, Vec<SkippedCurationOperation>) {
    let mut valid = Vec::new();
    let mut skipped = Vec::new();
    for op in local_ops {
        if op.status != "pending" {
            continue;
        }
        match validate_src_operation(conn, op) {
            Ok(()) => valid.push(op.clone()),
            Err(err) => skipped.push(SkippedCurationOperation {
                op_id: op.op_id.clone(),
                summary: format!("{} (ação {})", op.field, op.record_id),
                reason: err.to_string(),
            }),
        }
    }
    (valid, skipped)
}

fn src_operation_to_json(op: &ProjectCurationOperation) -> Json {
    let mut m = Map::new();
    m.insert("op_id".into(), Json::String(op.op_id.clone()));
    m.insert("op".into(), Json::String("set_field".into()));
    m.insert("acao_id".into(), Json::String(op.record_id.clone()));
    m.insert(
        "processo".into(),
        Json::String(op.processo.clone().unwrap_or_default()),
    );
    m.insert("field".into(), Json::String(op.field.clone()));
    m.insert(
        "old_value".into(),
        match &op.old_value {
            Some(s) => Json::String(s.clone()),
            None => Json::Null,
        },
    );
    m.insert("new_value".into(), Json::String(op.new_value.clone()));
    m.insert("reason".into(), Json::String(op.reason.clone()));
    m.insert(
        "author".into(),
        Json::String(sanitize_public_author(&op.author)),
    );
    m.insert("created_at".into(), Json::String(op.created_at.clone()));
    Json::Object(m)
}

pub fn build_src_curations_json(
    valid_ops: &[ProjectCurationOperation],
    remote_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, AppError> {
    let mut by_id: BTreeMap<String, Json> = BTreeMap::new();
    if let Some(bytes) = remote_bytes {
        let trimmed = std::str::from_utf8(bytes)
            .map_err(|e| AppError::Validation(format!("curadoria.json remoto inválido: {e}")))?
            .trim();
        if !trimmed.is_empty() {
            let parsed: Json = serde_json::from_str(trimmed)
                .map_err(|e| AppError::Validation(format!("curadoria.json remoto malformado: {e}")))?;
            if let Some(arr) = parsed.get("operations").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(op_id) = item.get("op_id").and_then(|v| v.as_str()) {
                        by_id.insert(op_id.to_string(), item.clone());
                    }
                }
            }
        }
    }
    for op in valid_ops {
        by_id.insert(op.op_id.clone(), src_operation_to_json(op));
    }
    let mut operations: Vec<Json> = by_id.into_values().collect();
    operations.sort_by(|a, b| {
        let at = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let bt = b.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let ai = a.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
        let bi = b.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
        (at, ai).cmp(&(bt, bi))
    });
    let payload = serde_json::json!({
        "format_version": 1,
        "operations": operations,
    });
    serde_json::to_vec_pretty(&payload)
        .map_err(|e| AppError::Internal(format!("falha ao serializar curadoria.json: {e}")))
}

pub fn reconcile_src_report(
    conn: &mut Connection,
    report_bytes: Option<&[u8]>,
) -> Result<ProjectReportReconcileSummary, AppError> {
    let Some(bytes) = report_bytes else {
        return Ok(ProjectReportReconcileSummary::default());
    };
    let trimmed = std::str::from_utf8(bytes)
        .map_err(|e| AppError::Validation(format!("curadoria_relatorio.json inválido: {e}")))?
        .trim();
    if trimmed.is_empty() {
        return Ok(ProjectReportReconcileSummary::default());
    }
    let parsed: Json = serde_json::from_str(trimmed).map_err(|e| {
        AppError::Validation(format!("curadoria_relatorio.json malformado: {e}"))
    })?;
    let mut summary = ProjectReportReconcileSummary {
        report_present: true,
        ..Default::default()
    };
    let Some(ops) = parsed.get("operations").and_then(|v| v.as_array()) else {
        return Ok(summary);
    };
    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;
    for item in ops {
        let Some(op_id) = item.get("op_id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(outcome) = item.get("outcome").and_then(|v| v.as_str()) else {
            continue;
        };
        if !matches!(
            outcome,
            "applied" | "already_matched" | "conflict" | "superseded" | "invalid" | "missing_record"
        ) {
            continue;
        }
        let reason = item
            .get("reason")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let source_value = item
            .get("source_value")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let changed = tx.execute(
            "UPDATE project_curation_operations \
             SET status = ?1, report_outcome = ?1, report_reason = ?2, \
                 report_source_value = ?3, updated_at = ?4 \
             WHERE project = 'src' AND op_id = ?5",
            params![outcome, reason, source_value, now, op_id],
        )?;
        if changed > 0 {
            summary.updated += 1;
            match outcome {
                "applied" => summary.applied += 1,
                "already_matched" => summary.already_matched += 1,
                "conflict" => summary.conflict += 1,
                "superseded" => summary.superseded += 1,
                "invalid" => summary.invalid += 1,
                "missing_record" => summary.missing_record += 1,
                _ => {}
            }
        }
    }
    tx.commit()?;
    Ok(summary)
}

pub fn reapply_src_open_operations(conn: &mut Connection) -> Result<(usize, usize), AppError> {
    let mut stmt = conn.prepare(
        "SELECT record_id, field, new_value FROM project_curation_operations \
         WHERE project = 'src' AND status IN ('pending', 'sent', 'conflict') \
         ORDER BY created_at ASC, op_id ASC",
    )?;
    let ops: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);

    let mut applied = 0usize;
    let mut skipped = 0usize;
    for (acao_id, field, new_val) in ops {
        let db_row: Option<(i64, String)> = conn
            .query_row(
                "SELECT id, raw_json FROM src_acoes WHERE acao_id = ?1 LIMIT 1",
                [&acao_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((id, raw_str)) = db_row else {
            skipped += 1;
            continue;
        };
        if apply_src_label_value(conn, id, &raw_str, &field, Some(new_val)).is_ok() {
            applied += 1;
        } else {
            skipped += 1;
        }
    }
    Ok((applied, skipped))
}

// =========================================================================
// Egressos-Dados curation domain
// =========================================================================

pub fn extract_alumni_slug(obj: &Map<String, Json>) -> Option<String> {
    for key in ["slug", "perfil", "linkedin", "linkedin_url", "url"] {
        let Some(raw) = obj.get(key).and_then(|v| v.as_str()) else {
            continue;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.split_whitespace().count() != 1 {
            continue;
        }
        let no_query = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
        let candidate = no_query.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if !candidate.is_empty() && candidate.split_whitespace().count() == 1 {
            return Some(candidate.to_string());
        }
    }
    None
}

pub fn apply_egressos_dados_edit_with_curation(
    conn: &mut Connection,
    id: i64,
    payload: &Record,
    propagate: bool,
    reason: &str,
    author: &str,
) -> Result<crate::egressos_dados_domain::EgressosDadosMutationResult, AppError> {
    let existing: Option<(String, String, String)> = conn
        .query_row(
            "SELECT file_key, section_key, raw_json FROM egressos_dados_rows WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (file_key, section_key, old_raw_str) = existing.ok_or(AppError::NotFound)?;
    let old_obj: Map<String, Json> = serde_json::from_str(&old_raw_str)?;
    let slug_opt = extract_alumni_slug(&old_obj);

    let mut clean_payload = Record::new();
    let mut etl_changes: Vec<(&'static str, Option<String>, Option<String>, Option<String>)> =
        Vec::new();

    for (k, v) in payload {
        if k == "_curation_reason" {
            continue;
        }
        clean_payload.insert(k.clone(), v.clone());
        if let Some(&accepted_field) = EGRESSOS_DADOS_ACCEPTED_FIELDS
            .iter()
            .find(|&&f| f == k.as_str())
        {
            if slug_opt.is_some() {
                let old_val = old_obj.get(accepted_field).and_then(json_to_clean_opt);
                let new_val = json_to_clean_opt(v);
                if old_val != new_val {
                    etl_changes.push((accepted_field, old_val.clone(), new_val, old_val));
                }
            }
        }
    }

    if etl_changes.is_empty() {
        return crate::egressos_dados_domain::update_row(conn, id, &clean_payload, propagate);
    }

    let reason_trimmed = reason.trim();
    if reason_trimmed.is_empty() {
        return Err(AppError::Validation(
            "O motivo da correção (reason) é obrigatório.".into(),
        ));
    }
    let slug = slug_opt.expect("checked above");
    let author_val_str = sanitize_public_author(author);
    let author_val = author_val_str.as_str();

    let result = crate::egressos_dados_domain::update_row(conn, id, &clean_payload, propagate)?;
    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;

    for (field, old_val, new_val_opt, old_raw) in etl_changes {
        let existing_op: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT op_id, old_value FROM project_curation_operations \
                 WHERE project = 'egressos_dados' AND record_id = ?1 AND field = ?2 AND status = 'pending' LIMIT 1",
                params![slug, field],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let is_revert = matches!(&existing_op, Some((_, ov)) if *ov == new_val_opt);
        let new_val = match new_val_opt {
            Some(s) if !s.trim().is_empty() => s,
            _ if is_revert => {
                if let Some((op_id, _)) = existing_op {
                    tx.execute(
                        "DELETE FROM project_curation_operations WHERE op_id = ?1",
                        [op_id],
                    )?;
                }
                continue;
            }
            _ => {
                return Err(AppError::Validation(format!(
                    "O campo '{field}' não pode ficar vazio em uma operação de curadoria de egressos-dados."
                )));
            }
        };

        if let Some((existing_op_id, existing_old_val)) = existing_op {
            if Some(new_val.clone()) == existing_old_val {
                tx.execute(
                    "DELETE FROM project_curation_operations WHERE op_id = ?1",
                    [existing_op_id],
                )?;
            } else {
                tx.execute(
                    "UPDATE project_curation_operations \
                     SET new_value = ?1, reason = ?2, author = ?3, created_at = ?4, updated_at = ?4 \
                     WHERE op_id = ?5",
                    params![new_val, reason_trimmed, author_val, now, existing_op_id],
                )?;
            }
        } else {
            let op_id = new_uuid_v4(&tx)?;
            tx.execute(
                "INSERT INTO project_curation_operations \
                 (op_id, project, op, record_id, file_key, section_key, field, old_value, new_value, \
                  old_raw_value, reason, author, created_at, status, updated_at) \
                 VALUES (?1, 'egressos_dados', 'set_field', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pending', ?11)",
                params![
                    op_id,
                    slug,
                    file_key,
                    section_key,
                    field,
                    old_val,
                    new_val,
                    old_raw,
                    reason_trimmed,
                    author_val,
                    now,
                ],
            )?;
        }
    }

    tx.commit()?;
    Ok(result)
}

fn has_invisible_or_control_char(s: &str) -> bool {
    s.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '\u{200B}'
                    | '\u{200C}'
                    | '\u{200D}'
                    | '\u{200E}'
                    | '\u{200F}'
                    | '\u{2060}'
                    | '\u{FEFF}'
                    | '\u{00AD}'
            )
    })
}

fn has_money_pattern(s: &str) -> bool {
    let upper = s.to_ascii_uppercase();
    if upper.contains("R$") || upper.contains("US$") || s.contains('€') || s.contains('£') {
        return true;
    }
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'$' {
            let left_digit = i > 0 && bytes[i - 1].is_ascii_digit();
            let right_digit = i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
            if left_digit || right_digit {
                return true;
            }
        }
    }
    false
}

fn has_hex_color_code(s: &str) -> bool {
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'#' {
            let mut len = 0usize;
            while i + 1 + len < bytes.len() && bytes[i + 1 + len].is_ascii_hexdigit() {
                len += 1;
            }
            let next_is_alnum = i + 1 + len < bytes.len() && bytes[i + 1 + len].is_ascii_alphanumeric();
            if !next_is_alnum && matches!(len, 3 | 6) {
                return true;
            }
        }
    }
    false
}

fn load_egressos_full_names(conn: &Connection) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare("SELECT raw_json FROM egressos_dados_rows")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut names = HashSet::new();
    for raw_res in rows {
        let raw_str = raw_res?;
        if let Ok(obj) = serde_json::from_str::<Map<String, Json>>(&raw_str) {
            for k in ["nome", "name", "nome_completo", "label", "rotulo"] {
                if let Some(s) = obj.get(k).and_then(|v| v.as_str()) {
                    let norm: String = s
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase();
                    if norm.split_whitespace().count() >= 2 {
                        names.insert(norm);
                    }
                }
            }
        }
    }
    Ok(names.into_iter().collect())
}

pub fn validate_egressos_dados_operation(
    conn: &Connection,
    op: &ProjectCurationOperation,
    known_names: &[String],
) -> Result<(), AppError> {
    if !is_valid_uuid(op.op_id.trim()) {
        return Err(AppError::Validation(format!(
            "op_id_invalido: '{}'.",
            op.op_id
        )));
    }
    if op.op != "set_field" {
        return Err(AppError::Validation(format!(
            "op_desconhecida: '{}'.",
            op.op
        )));
    }
    let slug = op.record_id.trim();
    if slug.is_empty() || slug.split_whitespace().count() != 1 || slug.contains('/') {
        return Err(AppError::Validation(format!("slug_invalido: '{slug}'.")));
    }
    if !EGRESSOS_DADOS_ACCEPTED_FIELDS.contains(&op.field.as_str()) {
        return Err(AppError::Validation(format!(
            "campo_nao_aceito: '{}'.",
            op.field
        )));
    }

    let nv = op.new_value.trim();
    if nv.is_empty() {
        return Err(AppError::Validation("new_value_vazio.".into()));
    }
    if nv.chars().count() > 160 {
        return Err(AppError::Validation(
            "new_value_longo: máximo de 160 caracteres.".into(),
        ));
    }
    if op.new_value.contains('\n') || op.new_value.contains('\r') || has_invisible_or_control_char(&op.new_value) {
        return Err(AppError::Validation(
            "new_value_caractere: quebras de linha ou caracteres invisíveis/de controle não são permitidos."
                .into(),
        ));
    }
    if nv.contains('<')
        || nv.contains('>')
        || detect_pii_in_text(nv).is_some()
        || has_money_pattern(nv)
        || has_hex_color_code(nv)
    {
        return Err(AppError::Validation(
            "new_value_proibido: contém e-mail, telefone, valor monetário, marcação HTML ou código de cor."
                .into(),
        ));
    }

    let nv_norm = nv
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    for full_name in known_names {
        if nv_norm.contains(full_name.as_str()) {
            return Err(AppError::Validation(
                "new_value_nome: contém o nome completo de alguém do cadastro de egressos.".into(),
            ));
        }
    }

    if op.reason.trim().is_empty() {
        return Err(AppError::Validation("reason_ausente.".into()));
    }
    if op.author.trim().is_empty() {
        return Err(AppError::Validation("author_ausente.".into()));
    }
    if let Some(kind) = detect_pii_in_text(&op.reason) {
        return Err(AppError::Validation(format!(
            "reason bloqueado pela barreira LGPD (possível {kind})."
        )));
    }
    if let Some(kind) = detect_pii_in_text(&op.author) {
        return Err(AppError::Validation(format!(
            "author bloqueado pela barreira LGPD (possível {kind})."
        )));
    }
    if !is_valid_iso8601_with_tz(&op.created_at) {
        return Err(AppError::Validation(format!(
            "created_at_invalido: '{}'.",
            op.created_at
        )));
    }

    let _ = conn;
    Ok(())
}

pub fn partition_egressos_dados_pending_for_upload(
    conn: &Connection,
    local_ops: &[ProjectCurationOperation],
) -> Result<
    (
        Vec<ProjectCurationOperation>,
        Vec<String>,
        Vec<SkippedCurationOperation>,
    ),
    AppError,
> {
    let known_names = load_egressos_full_names(conn)?;
    let mut valid = Vec::new();
    let mut removal_ids = Vec::new();
    let mut skipped = Vec::new();

    for op in local_ops {
        if op.status == "pending_removal" {
            removal_ids.push(op.op_id.clone());
            continue;
        }
        if op.status != "pending" {
            continue;
        }
        match validate_egressos_dados_operation(conn, op, &known_names) {
            Ok(()) => valid.push(op.clone()),
            Err(err) => skipped.push(SkippedCurationOperation {
                op_id: op.op_id.clone(),
                summary: format!("{} ({})", op.field, op.record_id),
                reason: err.to_string(),
            }),
        }
    }
    Ok((valid, removal_ids, skipped))
}

fn egressos_dados_operation_to_json(op: &ProjectCurationOperation) -> Json {
    let mut m = Map::new();
    m.insert("op_id".into(), Json::String(op.op_id.clone()));
    m.insert("op".into(), Json::String("set_field".into()));
    m.insert("slug".into(), Json::String(op.record_id.clone()));
    m.insert("field".into(), Json::String(op.field.clone()));
    m.insert(
        "old_value".into(),
        match &op.old_value {
            Some(s) => Json::String(s.clone()),
            None => Json::Null,
        },
    );
    m.insert("new_value".into(), Json::String(op.new_value.clone()));
    m.insert("reason".into(), Json::String(op.reason.clone()));
    m.insert(
        "author".into(),
        Json::String(sanitize_public_author(&op.author)),
    );
    m.insert("created_at".into(), Json::String(op.created_at.clone()));
    Json::Object(m)
}

pub fn build_egressos_dados_curations_json(
    valid_ops: &[ProjectCurationOperation],
    removal_ids: &[String],
    remote_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, AppError> {
    let remove_set: HashSet<&str> = removal_ids.iter().map(String::as_str).collect();
    let mut by_id: BTreeMap<String, Json> = BTreeMap::new();

    if let Some(bytes) = remote_bytes {
        let trimmed = std::str::from_utf8(bytes)
            .map_err(|e| AppError::Validation(format!("data/curadoria.json remoto inválido: {e}")))?
            .trim();
        if !trimmed.is_empty() {
            let parsed: Json = serde_json::from_str(trimmed).map_err(|e| {
                AppError::Validation(format!("data/curadoria.json remoto malformado: {e}"))
            })?;
            if let Some(arr) = parsed.get("operations").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(op_id) = item.get("op_id").and_then(|v| v.as_str()) {
                        if !remove_set.contains(op_id) {
                            by_id.insert(op_id.to_string(), item.clone());
                        }
                    }
                }
            }
        }
    }

    for op in valid_ops {
        if !remove_set.contains(op.op_id.as_str()) {
            by_id.insert(op.op_id.clone(), egressos_dados_operation_to_json(op));
        }
    }

    let mut operations: Vec<Json> = by_id.into_values().collect();
    operations.sort_by(|a, b| {
        let at = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let bt = b.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let ai = a.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
        let bi = b.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
        (at, ai).cmp(&(bt, bi))
    });

    let payload = serde_json::json!({
        "format_version": 1,
        "operations": operations,
    });
    serde_json::to_vec_pretty(&payload)
        .map_err(|e| AppError::Internal(format!("falha ao serializar data/curadoria.json: {e}")))
}

pub fn reconcile_egressos_dados_report(
    conn: &mut Connection,
    report_bytes: Option<&[u8]>,
) -> Result<ProjectReportReconcileSummary, AppError> {
    let Some(bytes) = report_bytes else {
        return Ok(ProjectReportReconcileSummary::default());
    };
    let trimmed = std::str::from_utf8(bytes)
        .map_err(|e| AppError::Validation(format!("curadoria_relatorio.json inválido: {e}")))?
        .trim();
    if trimmed.is_empty() {
        return Ok(ProjectReportReconcileSummary::default());
    }
    let parsed: Json = serde_json::from_str(trimmed).map_err(|e| {
        AppError::Validation(format!("curadoria_relatorio.json malformado: {e}"))
    })?;
    let mut summary = ProjectReportReconcileSummary {
        report_present: true,
        ..Default::default()
    };
    let Some(ops) = parsed.get("operations").and_then(|v| v.as_array()) else {
        return Ok(summary);
    };
    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;
    for item in ops {
        let Some(op_id) = item.get("op_id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(outcome) = item.get("outcome").and_then(|v| v.as_str()) else {
            continue;
        };
        if !matches!(
            outcome,
            "applied" | "already_matched" | "conflict" | "invalid" | "missing_record"
        ) {
            continue;
        }
        let reason = item
            .get("reason")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let source_value = item
            .get("source_value")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let changed = tx.execute(
            "UPDATE project_curation_operations \
             SET status = ?1, report_outcome = ?1, report_reason = ?2, \
                 report_source_value = ?3, updated_at = ?4 \
             WHERE project = 'egressos_dados' AND op_id = ?5 AND status != 'pending_removal'",
            params![outcome, reason, source_value, now, op_id],
        )?;
        if changed > 0 {
            summary.updated += 1;
            match outcome {
                "applied" => summary.applied += 1,
                "already_matched" => summary.already_matched += 1,
                "conflict" => summary.conflict += 1,
                "invalid" => summary.invalid += 1,
                "missing_record" => summary.missing_record += 1,
                _ => {}
            }
        }
    }
    tx.commit()?;
    Ok(summary)
}

pub fn reapply_egressos_dados_open_operations(
    conn: &mut Connection,
) -> Result<(usize, usize), AppError> {
    let mut stmt = conn.prepare(
        "SELECT record_id, field, new_value FROM project_curation_operations \
         WHERE project = 'egressos_dados' AND status IN ('pending', 'sent', 'conflict') \
         ORDER BY created_at ASC, op_id ASC",
    )?;
    let ops: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);

    let mut applied = 0usize;
    let mut skipped = 0usize;
    for (slug, field, new_val) in ops {
        let mut row_stmt = conn.prepare(
            "SELECT id, raw_json FROM egressos_dados_rows WHERE record_key = ?1",
        )?;
        let matches: Vec<(i64, String)> = row_stmt
            .query_map([&slug], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(row_stmt);

        if matches.is_empty() {
            skipped += 1;
            continue;
        }
        let mut row_updated = false;
        for (row_id, raw_str) in matches {
            if let Ok(mut obj) = serde_json::from_str::<Map<String, Json>>(&raw_str) {
                obj.insert(field.clone(), Json::String(new_val.clone()));
                let new_raw = Json::Object(obj).to_string();
                conn.execute(
                    "UPDATE egressos_dados_rows SET raw_json = ?1 WHERE id = ?2",
                    params![new_raw, row_id],
                )?;
                row_updated = true;
            }
        }
        if row_updated {
            applied += 1;
        } else {
            skipped += 1;
        }
    }
    Ok((applied, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use serde_json::json;

    fn seed_src(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO src_acoes (id, acao_id, processo, titulo, coordenador, campus, raw_json) VALUES
             (1, '108', '23158.000916/2013-02', 'Ação Alpha', 'Maria Silva', 'Vitória',
              '{\"acao_id\":\"108\",\"Processo nº\":\"23158.000916/2013-02\",\"Título ação\":\"Ação Alpha\",\"Campus\":\"Vitória\",\"Coordenador(a)\":\"Maria Silva\",\"Natureza\":\"Extensão\"}'),
             (2, '109', '23158.000917/2013-02', 'Ação Beta', 'João Souza', 'Serra',
              '{\"acao_id\":\"109\",\"Processo nº\":\"23158.000917/2013-02\",\"Título ação\":\"Ação Beta\",\"Campus\":\"Serra\",\"Coordenador(a)\":\"João Souza\",\"Natureza\":\"(inferida)\"}');",
        )
        .unwrap();
    }

    fn seed_egressos_dados(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO egressos_dados_files (file_key, kind, primary_section, envelope_json, imported_at) VALUES
             ('alunos', 'object', 'items', '{}', '2026-12-15T10:00:00Z');
             INSERT INTO egressos_dados_rows (id, file_key, section_key, ord, record_key, search_text, raw_json) VALUES
             (1, 'alunos', 'items', 0, 'pessoa-inventada-exemplo', 'Fulana Silva',
              '{\"slug\":\"pessoa-inventada-exemplo\",\"nome\":\"Fulana Silva\",\"cargo_atual\":\"Desenvolvedora\",\"empresa_atual\":\"Acme\",\"local_atual\":\"Vitória\"}'),
             (2, 'alunos', 'items', 1, 'cicrano-santos', 'Cicrano Santos',
              '{\"slug\":\"cicrano-santos\",\"nome\":\"Cicrano Santos\",\"cargo_atual\":\"Analista\"}');",
        )
        .unwrap();
    }

    #[test]
    fn src_curation_records_accepted_fields_strips_inferida_and_validates_contract() {
        let mut conn = db::open_in_memory().unwrap();
        seed_src(&conn);

        // Campo não aceito (`titulo`) atualiza apenas localmente sem reason
        let mut local_payload = Record::new();
        local_payload.insert("titulo".into(), json!("Ação Alpha Atualizada"));
        apply_src_acao_edit_with_curation(&mut conn, 1, &local_payload, "", "curador").unwrap();
        assert_eq!(list_project_operations(&conn, "src", None).unwrap().items.len(), 0);

        // Campo aceito (`campus`) grava pending com acao_id e processo
        let mut campus_payload = Record::new();
        campus_payload.insert("campus".into(), json!("Serra"));
        apply_src_acao_edit_with_curation(&mut conn, 1, &campus_payload, "Campus correto", "curador@ifes.edu.br").unwrap();

        // Campo com "(inferida)" no SRC grava old_value = None
        let mut nat_payload = Record::new();
        nat_payload.insert("natureza".into(), json!("Extensão"));
        apply_src_acao_edit_with_curation(&mut conn, 2, &nat_payload, "Natureza oficial", "curador").unwrap();

        let list = list_project_operations(&conn, "src", None).unwrap();
        assert_eq!(list.items.len(), 2);
        let op_nat = list.items.iter().find(|o| o.record_id == "109").unwrap();
        assert_eq!(op_nat.old_value, None);

        let (valid, skipped) = partition_src_pending_for_upload(&conn, &list.items);
        assert!(skipped.is_empty());
        assert_eq!(valid.len(), 2);

        let json_bytes = build_src_curations_json(&valid, None).unwrap();
        let parsed: Json = serde_json::from_slice(&json_bytes).unwrap();
        assert_eq!(parsed["format_version"], json!(1));
        let op0 = parsed["operations"][0].as_object().unwrap();
        assert_eq!(op0.len(), 10);
        assert!(!op0["author"].as_str().unwrap().contains('@'));
    }

    #[test]
    fn src_validation_blocks_lgpd_bad_coord_and_nonexistent_values() {
        let conn = db::open_in_memory().unwrap();
        seed_src(&conn);

        let base = ProjectCurationOperation {
            op_id: "6f1c2b9e-0d3a-4c55-9a51-2f3c8e7d1a10".into(),
            project: "src".into(),
            op: "set_field".into(),
            record_id: "108".into(),
            processo: Some("23158.000916/2013-02".into()),
            file_key: None,
            section_key: None,
            field: "Campus".into(),
            old_value: Some("Vitória".into()),
            new_value: "Campus Inexistente".into(),
            reason: "Motivo".into(),
            author: "curador".into(),
            created_at: "2026-12-10T12:00:00Z".into(),
            status: "pending".into(),
            report_outcome: None,
            report_reason: None,
            report_source_value: None,
        };
        assert!(validate_src_operation(&conn, &base).is_err());

        let mut bad_coord = base.clone();
        bad_coord.field = "Coordenador(a)".into();
        bad_coord.new_value = "Maria123".into();
        assert!(validate_src_operation(&conn, &bad_coord).is_err());

        bad_coord.new_value = "Maria Silva".into();
        assert!(validate_src_operation(&conn, &bad_coord).is_ok());

        let mut bad_lgpd = bad_coord.clone();
        bad_lgpd.reason = "CPF 123.456.789-01".into();
        assert!(validate_src_operation(&conn, &bad_lgpd).is_err());
    }

    #[test]
    fn egressos_dados_curation_validates_strictly_and_handles_pending_removal() {
        let mut conn = db::open_in_memory().unwrap();
        seed_egressos_dados(&conn);

        let mut payload = Record::new();
        payload.insert("cargo_atual".into(), json!("Desenvolvedora Sênior"));
        apply_egressos_dados_edit_with_curation(
            &mut conn,
            1,
            &payload,
            false,
            "Promoção confirmada",
            "curador",
        )
        .unwrap();

        let list = list_project_operations(&conn, "egressos_dados", None).unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].record_id, "pessoa-inventada-exemplo");

        let (valid, rem, skipped) =
            partition_egressos_dados_pending_for_upload(&conn, &list.items).unwrap();
        assert!(skipped.is_empty());
        assert!(rem.is_empty());
        assert_eq!(valid.len(), 1);

        // Rejeita e-mail, cor hex, >160 chars e nome completo do cadastro
        let names = load_egressos_full_names(&conn).unwrap();
        for bad_val in [
            "dev@empresa.com",
            "Empresa #A1B2C3",
            "R$ 5000",
            "<b>Cargo</b>",
            "Trabalho com Cicrano Santos aqui",
            &"a".repeat(161),
        ] {
            let mut bad_op = list.items[0].clone();
            bad_op.new_value = bad_val.to_string();
            assert!(
                validate_egressos_dados_operation(&conn, &bad_op, &names).is_err(),
                "expected failure for {bad_val}"
            );
        }

        // Simula envio -> sent -> mark pending_removal -> JSON vazio []
        let op_id = list.items[0].op_id.clone();
        mark_project_operations_sent(&mut conn, "egressos_dados", &[op_id.clone()]).unwrap();
        mark_operation_pending_removal(&mut conn, "egressos_dados", &op_id).unwrap();
        let remote = build_egressos_dados_curations_json(&valid, &[], None).unwrap();
        let after_rem =
            build_egressos_dados_curations_json(&[], &[op_id], Some(&remote)).unwrap();
        let parsed: Json = serde_json::from_slice(&after_rem).unwrap();
        assert_eq!(parsed["operations"], json!([]));
    }

    #[test]
    fn reconcile_reports_and_reapplies_open_ops_for_both_projects() {
        let mut conn = db::open_in_memory().unwrap();
        seed_src(&conn);
        seed_egressos_dados(&conn);

        conn.execute_batch(
            "INSERT INTO project_curation_operations
             (op_id, project, op, record_id, processo, field, old_value, new_value, reason, author, created_at, status, updated_at)
             VALUES
             ('00000000-0000-4000-8000-000000000001', 'src', 'set_field', '108', '23158.000916/2013-02', 'Campus', 'Vitória', 'Serra', 'R', 'a', '2026-12-10T10:00:00Z', 'sent', '2026-12-10T10:00:00Z'),
             ('00000000-0000-4000-8000-000000000002', 'egressos_dados', 'set_field', 'pessoa-inventada-exemplo', NULL, 'empresa_atual', 'Acme', 'TechCorp', 'R', 'a', '2026-12-10T10:00:00Z', 'sent', '2026-12-10T10:00:00Z');",
        )
        .unwrap();

        let src_report = serde_json::to_vec(&json!({
            "format_version": 1,
            "operations": [
                {"op_id": "00000000-0000-4000-8000-000000000001", "outcome": "conflict", "source_value": "Cariacica"}
            ]
        }))
        .unwrap();
        let src_sum = reconcile_src_report(&mut conn, Some(&src_report)).unwrap();
        assert_eq!(src_sum.conflict, 1);
        let (reapplied_src, _) = reapply_src_open_operations(&mut conn).unwrap();
        assert_eq!(reapplied_src, 1);

        let eg_report = serde_json::to_vec(&json!({
            "format_version": 1,
            "operations": [
                {"op_id": "00000000-0000-4000-8000-000000000002", "outcome": "applied"}
            ]
        }))
        .unwrap();
        let eg_sum = reconcile_egressos_dados_report(&mut conn, Some(&eg_report)).unwrap();
        assert_eq!(eg_sum.applied, 1);
    }
}
