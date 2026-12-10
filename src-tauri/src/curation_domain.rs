//! Horizon v2 curation operations log (SEP-045 / Issue #5).
//!
//! Every field edit on a Horizon v2 record (`hv2_*`) is stored atomically both
//! in the local `hv2_*` row (for immediate curator visibility) and as a
//! `set_field` operation in `hv2_curation_operations` identified by `horizon_id`.
//! Relational fields (`campus`, `research_group`, `organization`) store the
//! target record's stable `horizon_id` in `new_value` and `old_value`.

use crate::crud::{self, Record};
use crate::error::AppError;
use crate::registry::{self, EntityDef};
use rusqlite::{params, types::Value as SqlValue, Connection, OptionalExtension};
use serde_json::Value as Json;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct CurationOperation {
    pub op_id: String,
    pub op: String,
    pub entity_type: String,
    pub horizon_id: String,
    pub target_route: String,
    pub field: Option<String>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_horizon_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged_horizon_ids: Option<Vec<String>>,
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

/// Pending curation operation skipped during upload validation (SEP-052 / Issue #12).
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct SkippedCurationOperation {
    pub op_id: String,
    pub summary: String,
    pub reason: String,
}

/// Entity types accepted by `horizon_etl` (spec 046) for `merge` operations (SEP-046).
pub const MERGEABLE_ENTITY_TYPES: &[&str] = &["person", "organization", "research_group"];

/// Canonical initiative statuses accepted by `horizon_etl` (spec 046 / SEP-047).
pub const ALLOWED_INITIATIVE_STATUSES: &[&str] = &[
    "Active",
    "Concluded",
    "In Progress",
    "Cancelled",
    "Unknown",
];

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct CurationStatusCounts {
    pub total: usize,
    pub pending: usize,
    pub sent: usize,
    pub applied: usize,
    pub already_matched: usize,
    pub conflict: usize,
    pub invalid: usize,
    pub missing_record: usize,
    pub superseded: usize,
}

/// Summary of `curation_report.json` reconciliation and local reapplication
/// executed at the end of `import_horizon_v2_archive` (SEP-048 / Issue #8).
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct CurationImportSummary {
    pub report_present: bool,
    pub updated: usize,
    pub applied: usize,
    pub already_matched: usize,
    pub conflict: usize,
    pub invalid: usize,
    pub missing_record: usize,
    pub superseded: usize,
    pub aliases_resolved: usize,
    pub reapplied: usize,
    pub reapply_skipped: usize,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct CurationOperationsList {
    pub items: Vec<CurationOperation>,
    pub counts: CurationStatusCounts,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct RelationalOption {
    pub id: i64,
    pub name: String,
    pub horizon_id: Option<String>,
}

/// Generate an RFC 4122 UUID v4 using SQLite's OS CSPRNG (`randomblob`).
pub fn new_uuid_v4(conn: &Connection) -> Result<String, AppError> {
    let uuid: String = conn.query_row(
        "SELECT lower(\
            hex(randomblob(4)) || '-' || \
            hex(randomblob(2)) || '-4' || \
            substr(hex(randomblob(2)), 2) || '-' || \
            substr('89ab', abs(random()) % 4 + 1, 1) || substr(hex(randomblob(2)), 2) || '-' || \
            hex(randomblob(6))\
        )",
        [],
        |r| r.get(0),
    )?;
    Ok(uuid)
}

/// Current UTC timestamp in ISO 8601 format (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn now_utc_iso8601(conn: &Connection) -> Result<String, AppError> {
    let ts: String = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| {
        r.get(0)
    })?;
    Ok(ts)
}

/// Maps relational field names on Horizon v2 entities to their target `hv2_*` route.
pub fn relational_target_route(field: &str) -> Option<&'static str> {
    match field {
        "campus" => Some("campuses"),
        "research_group" => Some("groups"),
        "organization" => Some("organizations"),
        _ => None,
    }
}

/// Derive the canonical `entity_type` from a `horizon_id` prefix (e.g.
/// `"initiative:sigpesq-pj:3521"` → `"initiative"`,
/// `"advisorship:sigpesq-pt:5016"` → `"advisorship"`). (SEP-051 / Issue #14)
pub fn entity_type_from_horizon_id(horizon_id: &str) -> Option<&str> {
    let trimmed = horizon_id.trim();
    let (prefix, rest) = trimmed.split_once(':')?;
    if prefix.is_empty() || rest.is_empty() {
        return None;
    }
    Some(prefix)
}

/// Spec 046: `(entity_type, field)` pairs that horizon_etl accepts in `set_field`.
pub fn etl_accepts_set_field(entity_type: &str, field: &str) -> bool {
    matches!(
        (entity_type, field),
        ("person" | "research_group" | "initiative", "campus")
            | ("person" | "organization", "name")
            | ("initiative", "status")
    )
}

fn json_to_optional_string(v: &Json) -> Option<String> {
    match v {
        Json::Null => None,
        Json::String(s) => {
            if s.is_empty() {
                None
            } else {
                Some(s.clone())
            }
        }
        other => Some(other.to_string()),
    }
}

fn lookup_target_by_id(
    conn: &Connection,
    target_def: &EntityDef,
    id: i64,
) -> Result<Option<(i64, String, Option<String>)>, AppError> {
    let sql = format!(
        "SELECT id, COALESCE(name, ''), horizon_id FROM {} WHERE id = ?1 LIMIT 1",
        target_def.table
    );
    conn.query_row(&sql, [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(Into::into)
}

fn lookup_target_by_horizon_id(
    conn: &Connection,
    target_def: &EntityDef,
    horizon_id: &str,
) -> Result<Option<(i64, String, Option<String>)>, AppError> {
    let sql = format!(
        "SELECT id, COALESCE(name, ''), horizon_id FROM {} WHERE horizon_id = ?1 LIMIT 1",
        target_def.table
    );
    conn.query_row(&sql, [horizon_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(Into::into)
}

/// Extract the `horizon_id` represented by an existing relational column value
/// (which may be a `horizon_id` string, a JSON object `{"id": 1, ...}`, or a
/// JSON array `[{"id": 1, ...}]`).
fn extract_relational_horizon_id(
    conn: &Connection,
    target_def: &EntityDef,
    raw: Option<&str>,
) -> Result<Option<String>, AppError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    // Direct horizon_id match in target table
    if let Some((_, _, Some(hid))) = lookup_target_by_horizon_id(conn, target_def, s)? {
        return Ok(Some(hid));
    }

    // Parse JSON object or array stored locally in hv2_*
    if let Ok(val) = serde_json::from_str::<Json>(s) {
        let obj = match &val {
            Json::Object(m) => Some(m),
            Json::Array(arr) => arr.first().and_then(|v| v.as_object()),
            _ => None,
        };
        if let Some(m) = obj {
            if let Some(hid) = m
                .get("horizon_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                return Ok(Some(hid.to_string()));
            }
            if let Some(id) = m.get("id").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
            }) {
                if let Some((_, _, hid)) = lookup_target_by_id(conn, target_def, id)? {
                    return Ok(hid);
                }
            }
        }
    }

    Ok(None)
}

/// Resolve an incoming relational field value (a target `horizon_id`, or JSON object/array)
/// into `(normalized_horizon_id, local_raw_storage_value)`.
/// Rejects targets that do not exist or lack a `horizon_id` (FR-007 / FR-008).
fn resolve_new_relational_value(
    conn: &Connection,
    field: &str,
    target_route: &str,
    incoming: Option<&str>,
    old_raw: Option<&str>,
) -> Result<(Option<String>, Option<String>), AppError> {
    let Some(raw) = incoming.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((None, None));
    };

    let target_def = registry::by_horizon_v2_route(target_route)?;

    // Determine whether local column stores a JSON array or a JSON object.
    let old_is_array = old_raw
        .and_then(|s| serde_json::from_str::<Json>(s).ok())
        .map(|v| v.is_array())
        .unwrap_or(false);

    // 1) Try resolving directly as a horizon_id
    let found = if let Some(row) = lookup_target_by_horizon_id(conn, target_def, raw)? {
        Some(row)
    } else if let Ok(val) = serde_json::from_str::<Json>(raw) {
        // 2) Try extracting from JSON object/array (e.g. if frontend kept JSON representation)
        let obj = match &val {
            Json::Object(m) => Some(m),
            Json::Array(arr) => arr.first().and_then(|v| v.as_object()),
            _ => None,
        };
        if let Some(m) = obj {
            if let Some(hid) = m.get("horizon_id").and_then(|v| v.as_str()) {
                lookup_target_by_horizon_id(conn, target_def, hid)?
            } else if let Some(id) = m.get("id").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
            }) {
                lookup_target_by_id(conn, target_def, id)?
            } else {
                None
            }
        } else {
            None
        }
    } else if let Ok(id) = raw.parse::<i64>() {
        lookup_target_by_id(conn, target_def, id)?
    } else {
        None
    };

    let Some((target_id, target_name, target_hid)) = found else {
        return Err(AppError::Validation(format!(
            "Registro de destino inválido para o campo relacional '{field}': '{raw}' não encontrado ou sem horizon_id."
        )));
    };

    let Some(hid) = target_hid.filter(|h| !h.trim().is_empty()) else {
        return Err(AppError::Validation(format!(
            "O registro de destino '{target_name}' (#{target_id}) selecionado para '{field}' não possui horizon_id associado."
        )));
    };

    let obj = serde_json::json!({
        "id": target_id,
        "name": target_name,
        "horizon_id": hid,
    });
    let local_json = if old_is_array {
        serde_json::to_string(&serde_json::json!([obj]))
            .map_err(|e| AppError::Internal(format!("falha ao serializar vínculo local: {e}")))?
    } else {
        serde_json::to_string(&obj)
            .map_err(|e| AppError::Internal(format!("falha ao serializar vínculo local: {e}")))?
    };

    Ok((Some(hid), Some(local_json)))
}

/// Apply an edit on a Horizon v2 record, atomically updating the local `hv2_*` row
/// and recording (or consolidating) `set_field` curation operations (SEP-045).
pub fn apply_set_field_edit(
    conn: &mut Connection,
    route: &str,
    id: i64,
    payload: &Record,
    reason: &str,
    author: &str,
) -> Result<Record, AppError> {
    let def = registry::by_horizon_v2_route(route)?;
    let table_entity_type = def.horizon_entity_type().ok_or_else(|| {
        AppError::Validation(format!("Entidade '{route}' não suporta curadoria por horizon_id."))
    })?;

    // Load current record (returns NotFound if missing).
    let current = crud::hv2_get(conn, route, id)?;

    // Determine effective entity_type from the record's horizon_id when available (Issue #14).
    let horizon_id_opt = current
        .get("horizon_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let entity_type_owned: String = horizon_id_opt
        .as_deref()
        .and_then(entity_type_from_horizon_id)
        .unwrap_or(table_entity_type)
        .to_string();
    let entity_type = entity_type_owned.as_str();

    // Determine which editable columns are present in payload and compare against current.
    struct PendingChange {
        field: &'static str,
        old_normalized: Option<String>,
        new_normalized: Option<String>,
        old_raw: Option<String>,
        new_raw: Option<String>,
    }

    let mut changes: Vec<PendingChange> = Vec::new();
    for &col in def.columns {
        if col == "id" || col == "horizon_id" {
            continue;
        }
        let Some(incoming_json) = payload.get(col) else {
            continue;
        };
        let old_raw = current.get(col).and_then(json_to_optional_string);
        let incoming_str = json_to_optional_string(incoming_json);

        if let Some(target_route) = relational_target_route(col) {
            let target_def = registry::by_horizon_v2_route(target_route)?;
            let old_hid = extract_relational_horizon_id(conn, target_def, old_raw.as_deref())?;

            // If payload echoes back the exact unchanged raw JSON string, skip without error.
            if incoming_str == old_raw {
                continue;
            }
            // If payload echoes back the exact unchanged horizon_id, skip.
            if incoming_str.is_some() && incoming_str == old_hid {
                continue;
            }

            let (new_hid, new_raw) = resolve_new_relational_value(
                conn,
                col,
                target_route,
                incoming_str.as_deref(),
                old_raw.as_deref(),
            )?;

            if new_hid == old_hid {
                continue;
            }

            changes.push(PendingChange {
                field: col,
                old_normalized: old_hid,
                new_normalized: new_hid,
                old_raw,
                new_raw,
            });
        } else {
            if incoming_str == old_raw {
                continue;
            }
            changes.push(PendingChange {
                field: col,
                old_normalized: old_raw.clone(),
                new_normalized: incoming_str.clone(),
                old_raw,
                new_raw: incoming_str,
            });
        }
    }

    // FR-004: if nothing actually changed, do not record any operation.
    if changes.is_empty() {
        return Ok(current);
    }

    // Issue #12 / FR-001 & FR-002: separate fields accepted by horizon_etl (spec 046)
    // from local-only fields. `advisorship` is never accepted by horizon_etl.
    let etl_changes: Vec<&PendingChange> = if entity_type == "advisorship" {
        Vec::new()
    } else {
        changes
            .iter()
            .filter(|c| etl_accepts_set_field(entity_type, c.field))
            .collect()
    };

    // If no ETL-accepted field changed (or record is `advisorship`), update local `hv2_*`
    // only, without requiring `reason` or `horizon_id` and without creating curation ops.
    if etl_changes.is_empty() {
        let assignments: Vec<String> = changes
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{} = ?{}", c.field, i + 1))
            .collect();
        let mut sql_vals: Vec<SqlValue> = changes
            .iter()
            .map(|c| match &c.new_raw {
                Some(s) => SqlValue::Text(s.clone()),
                None => SqlValue::Null,
            })
            .collect();
        sql_vals.push(SqlValue::Integer(id));
        conn.execute(
            &format!(
                "UPDATE {} SET {} WHERE id = ?{}",
                def.table,
                assignments.join(", "),
                sql_vals.len()
            ),
            rusqlite::params_from_iter(sql_vals),
        )?;
        return crud::hv2_get(conn, route, id);
    }

    // FR-003: reason is mandatory whenever at least one ETL-accepted field changed.
    let reason_trimmed = reason.trim();
    if reason_trimmed.is_empty() {
        return Err(AppError::Validation(
            "O motivo da correção (reason) é obrigatório.".into(),
        ));
    }

    // FR-008: record must have a horizon_id.
    let horizon_id = horizon_id_opt.ok_or_else(|| {
        AppError::Validation(
            "Este registro não possui horizon_id associado e não pode gerar operação de curadoria."
                .into(),
        )
    })?;

    let author_clean = author.trim();
    let author_value = if author_clean.is_empty() {
        "local"
    } else {
        author_clean
    };

    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;

    // 1) Update local hv2_* row with ALL changed columns (ETL-accepted and local-only).
    let assignments: Vec<String> = changes
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{} = ?{}", c.field, i + 1))
        .collect();
    let mut sql_vals: Vec<SqlValue> = changes
        .iter()
        .map(|c| match &c.new_raw {
            Some(s) => SqlValue::Text(s.clone()),
            None => SqlValue::Null,
        })
        .collect();
    sql_vals.push(SqlValue::Integer(id));
    tx.execute(
        &format!(
            "UPDATE {} SET {} WHERE id = ?{}",
            def.table,
            assignments.join(", "),
            sql_vals.len()
        ),
        rusqlite::params_from_iter(sql_vals),
    )?;

    // 2) Record or consolidate pending set_field operations ONLY for ETL-accepted fields.
    for change in &etl_changes {
        let existing: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT op_id, old_value FROM hv2_curation_operations \
                 WHERE op = 'set_field' AND entity_type = ?1 AND horizon_id = ?2 \
                 AND field = ?3 AND status = 'pending' LIMIT 1",
                params![entity_type, horizon_id, change.field],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let is_revert = matches!(&existing, Some((_, old)) if *old == change.new_normalized);
        let is_blank = change.new_normalized.as_deref().map_or(true, |s| s.trim().is_empty());
        if is_blank && !is_revert {
            return Err(AppError::Validation(format!(
                "O campo '{}' não pode ficar vazio em uma correção de curadoria.",
                change.field
            )));
        }

        if let Some((existing_op_id, existing_old_value)) = existing {
            if change.new_normalized == existing_old_value {
                // Reverted back to original ZIP value -> remove pending operation (Q1).
                tx.execute(
                    "DELETE FROM hv2_curation_operations WHERE op_id = ?1",
                    [&existing_op_id],
                )?;
            } else {
                // Consolidate preserving original old_value and old_raw_value (Q1).
                tx.execute(
                    "UPDATE hv2_curation_operations \
                     SET new_value = ?1, reason = ?2, author = ?3, created_at = ?4, updated_at = ?4 \
                     WHERE op_id = ?5",
                    params![
                        change.new_normalized,
                        reason_trimmed,
                        author_value,
                        now,
                        existing_op_id
                    ],
                )?;
            }
        } else {
            let op_id = new_uuid_v4(&tx)?;
            tx.execute(
                "INSERT INTO hv2_curation_operations \
                 (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
                  old_raw_value, reason, author, created_at, status, updated_at) \
                 VALUES (?1, 'set_field', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pending', ?11)",
                params![
                    op_id,
                    entity_type,
                    horizon_id,
                    route,
                    change.field,
                    change.old_normalized,
                    change.new_normalized,
                    change.old_raw,
                    reason_trimmed,
                    author_value,
                    now,
                ],
            )?;
        }
    }

    tx.commit()?;
    crud::hv2_get(conn, route, id)
}

/// Merge duplicate Horizon v2 records locally (`special::hv2_merge`) and record a
/// `merge` operation in `hv2_curation_operations` using `keep_horizon_id` and
/// `merged_horizon_ids` (SEP-046 / Issue #6). Never touches
/// `horizon_ids_canonical.json` or `horizon_id_aliases_canonical.json`.
pub fn apply_merge_with_curation(
    conn: &mut Connection,
    route: &str,
    source_ids: &[i64],
    resolved: &Record,
    reason: &str,
    author: &str,
) -> Result<Record, AppError> {
    let def = registry::by_horizon_v2_route(route)?;
    let entity_type = def.horizon_entity_type().ok_or_else(|| {
        AppError::Validation(format!(
            "Entidade '{route}' não suporta curadoria por horizon_id."
        ))
    })?;

    if !MERGEABLE_ENTITY_TYPES.contains(&entity_type) {
        return Err(AppError::Validation(format!(
            "Fusão com curadoria é permitida apenas para person, organization e research_group (recebido: '{entity_type}')."
        )));
    }

    let reason_trimmed = reason.trim();
    if reason_trimmed.is_empty() {
        return Err(AppError::Validation(
            "O motivo da fusão (reason) é obrigatório.".into(),
        ));
    }

    if source_ids.len() < 2 {
        return Err(AppError::Validation(
            "Selecione pelo menos dois registros para fundir.".into(),
        ));
    }
    let distinct: std::collections::HashSet<i64> = source_ids.iter().copied().collect();
    if distinct.len() != source_ids.len() {
        return Err(AppError::Validation(
            "A fusão recebeu o mesmo registro mais de uma vez; nada foi alterado.".into(),
        ));
    }

    // Validate horizon_id on keep record and every absorbed record BEFORE mutating anything.
    let (&keep_id, dup_ids) = source_ids.split_first().expect("len >= 2");
    let keep_rec = crud::hv2_get(conn, route, keep_id)?;
    let keep_horizon_id = keep_rec
        .get("horizon_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(format!(
                "O registro mantido (#{keep_id}) não possui horizon_id associado."
            ))
        })?
        .to_string();

    let mut merged_horizon_ids: Vec<String> = Vec::with_capacity(dup_ids.len());
    let mut seen_hids = std::collections::HashSet::new();
    for &dup_id in dup_ids {
        let dup_rec = crud::hv2_get(conn, route, dup_id)?;
        let dup_hid = dup_rec
            .get("horizon_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Validation(format!(
                    "O registro absorvido (#{dup_id}) não possui horizon_id associado."
                ))
            })?
            .to_string();

        if dup_hid == keep_horizon_id {
            return Err(AppError::Validation(format!(
                "O registro mantido e um registro absorvido possuem o mesmo horizon_id ('{keep_horizon_id}')."
            )));
        }
        if seen_hids.insert(dup_hid.clone()) {
            merged_horizon_ids.push(dup_hid);
        }
    }

    if merged_horizon_ids.is_empty() {
        return Err(AppError::Validation(
            "É necessário ao menos um registro absorvido com horizon_id distinto.".into(),
        ));
    }

    let merged_json = serde_json::to_string(&merged_horizon_ids)
        .map_err(|e| AppError::Internal(format!("falha ao serializar merged_horizon_ids: {e}")))?;

    // Apply the local merge on hv2_* tables (so curator immediately sees the unified result).
    let merged_record = crate::special::hv2_merge(conn, route, source_ids, resolved)?;

    // Record the merge curation operation in hv2_curation_operations.
    let op_id = new_uuid_v4(conn)?;
    let now = now_utc_iso8601(conn)?;
    let author_clean = author.trim();
    let author_value = if author_clean.is_empty() {
        "local"
    } else {
        author_clean
    };

    conn.execute(
        "INSERT INTO hv2_curation_operations \
         (op_id, op, entity_type, horizon_id, target_route, merged_horizon_ids_json, \
          reason, author, created_at, status, updated_at) \
         VALUES (?1, 'merge', ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?8)",
        params![
            op_id,
            entity_type,
            keep_horizon_id,
            route,
            merged_json,
            reason_trimmed,
            author_value,
            now,
        ],
    )?;

    Ok(merged_record)
}

/// List curation operations (most recent first), optionally filtered by status,
/// along with exact status counts (FR-009).
pub fn list_operations(
    conn: &Connection,
    status_filter: Option<&str>,
) -> Result<CurationOperationsList, AppError> {
    let mut counts = CurationStatusCounts::default();
    {
        let mut stmt = conn.prepare(
            "SELECT status, COUNT(*) FROM hv2_curation_operations GROUP BY status",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (st, n) = row?;
            let n = n as usize;
            counts.total += n;
            match st.as_str() {
                "pending" => counts.pending += n,
                "sent" => counts.sent += n,
                "applied" => counts.applied += n,
                "already_matched" => counts.already_matched += n,
                "conflict" => counts.conflict += n,
                "invalid" => counts.invalid += n,
                "missing_record" => counts.missing_record += n,
                "superseded" => counts.superseded += n,
                _ => {}
            }
        }
    }

    let filter = status_filter.map(str::trim).filter(|s| !s.is_empty() && *s != "all");
    let (sql, bind): (String, Vec<SqlValue>) = if let Some(st) = filter {
        (
            "SELECT op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
                    merged_horizon_ids_json, reason, author, created_at, status, \
                    report_outcome, report_reason, report_source_value \
             FROM hv2_curation_operations WHERE status = ?1 \
             ORDER BY created_at DESC, rowid DESC"
                .to_string(),
            vec![SqlValue::Text(st.to_string())],
        )
    } else {
        (
            "SELECT op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
                    merged_horizon_ids_json, reason, author, created_at, status, \
                    report_outcome, report_reason, report_source_value \
             FROM hv2_curation_operations \
             ORDER BY created_at DESC, rowid DESC"
                .to_string(),
            Vec::new(),
        )
    };

    let mut stmt = conn.prepare(&sql)?;
    let items = stmt
        .query_map(rusqlite::params_from_iter(bind), |r| {
            let op: String = r.get(1)?;
            let horizon_id: String = r.get(3)?;
            let merged_json: Option<String> = r.get(8)?;
            let merged_horizon_ids = merged_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok());
            let keep_horizon_id = if op == "merge" {
                Some(horizon_id.clone())
            } else {
                None
            };
            Ok(CurationOperation {
                op_id: r.get(0)?,
                op,
                entity_type: r.get(2)?,
                horizon_id,
                target_route: r.get(4)?,
                field: r.get(5)?,
                old_value: r.get(6)?,
                new_value: r.get(7)?,
                keep_horizon_id,
                merged_horizon_ids,
                reason: r.get(9)?,
                author: r.get(10)?,
                created_at: r.get(11)?,
                status: r.get(12)?,
                report_outcome: r.get(13)?,
                report_reason: r.get(14)?,
                report_source_value: r.get(15)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(CurationOperationsList { items, counts })
}

/// Atomically undo a `pending` `set_field` operation, restoring the local `hv2_*`
/// column to its original value (`old_raw_value`) and deleting the operation (FR-010).
pub fn undo_pending_operation(conn: &mut Connection, op_id: &str) -> Result<(), AppError> {
    let tx = conn.transaction()?;

    let row: Option<(String, String, String, String, Option<String>, Option<String>, Option<String>)> = tx
        .query_row(
            "SELECT op, status, target_route, horizon_id, field, old_value, old_raw_value \
             FROM hv2_curation_operations WHERE op_id = ?1",
            [op_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()?;

    let Some((op, status, target_route, horizon_id, field, old_value, old_raw_value)) = row else {
        return Err(AppError::NotFound);
    };

    if status != "pending" && status != "invalid" {
        return Err(AppError::Validation(format!(
            "Apenas operações pendentes ou inválidas podem ser removidas (status atual: '{status}')."
        )));
    }
    if status == "pending" {
        if op == "set_field" {
            if let Some(col) = field {
                let def = registry::by_horizon_v2_route(&target_route)?;
                if def.has_column(&col) && col != "id" && col != "horizon_id" {
                    let restore_val = old_raw_value.or(old_value);
                    let sql = format!(
                        "UPDATE {} SET {} = ?1 WHERE horizon_id = ?2",
                        def.table, col
                    );
                    tx.execute(&sql, params![restore_val, horizon_id])?;
                }
            }
        } else if op != "merge" {
            return Err(AppError::Validation(format!(
                "Desfazer não é suportado para operações do tipo '{op}'."
            )));
        }
    }

    tx.execute(
        "DELETE FROM hv2_curation_operations WHERE op_id = ?1",
        [op_id],
    )?;

    tx.commit()?;
    Ok(())
}

/// Return selectable records (`id`, `name`, `horizon_id`) for relational dropdowns
/// (`campuses`, `groups`, `organizations`) ordered by `name ASC` (FR-007).
pub fn list_relational_options(
    conn: &Connection,
    target_route: &str,
) -> Result<Vec<RelationalOption>, AppError> {
    if !matches!(target_route, "campuses" | "groups" | "organizations") {
        return Err(AppError::Validation(format!(
            "Alvo relacional inválido: '{target_route}'."
        )));
    }
    let def = registry::by_horizon_v2_route(target_route)?;
    let sql = format!(
        "SELECT id, COALESCE(name, ''), horizon_id FROM {} ORDER BY name COLLATE NOCASE ASC, id ASC",
        def.table
    );
    let mut stmt = conn.prepare(&sql)?;
    let options = stmt
        .query_map([], |r| {
            Ok(RelationalOption {
                id: r.get(0)?,
                name: r.get(1)?,
                horizon_id: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(options)
}

/// Sanitize local username so personal e-mail addresses are never published in
/// `horizon_curations.json` (SEP-047 / LGPD).
pub fn sanitize_public_author(author: &str) -> String {
    let trimmed = author.trim();
    if trimmed.is_empty() {
        return "local".to_string();
    }
    let handle = match trimmed.split_once('@') {
        Some((local, _)) => local.trim(),
        None => trimmed,
    };
    if handle.is_empty() {
        "local".to_string()
    } else {
        handle.to_string()
    }
}

fn is_ascii_digit_at(bytes: &[u8], idx: usize) -> bool {
    bytes.get(idx).is_some_and(|b| b.is_ascii_digit())
}

fn has_email_token(text: &str) -> bool {
    for raw_tok in text.split_whitespace() {
        let tok = raw_tok.trim_matches(|c: char| {
            matches!(
                c,
                '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | '.'
            )
        });
        let Some((local, domain)) = tok.split_once('@') else {
            continue;
        };
        if domain.contains('@') || local.is_empty() || domain.is_empty() {
            continue;
        }
        if !local.chars().any(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        if let Some((host, tld)) = domain.rsplit_once('.') {
            if !host.is_empty()
                && !host.starts_with('.')
                && !host.ends_with('.')
                && tld.len() >= 2
                && tld.chars().all(|c| c.is_ascii_alphabetic())
            {
                return true;
            }
        }
    }
    false
}

fn has_cpf_pattern(text: &str) -> bool {
    let bytes = text.as_bytes();
    let n = bytes.len();

    // 1) Formatted CPF: NNN.NNN.NNN-NN (14 bytes), bounded by non-digits.
    if n >= 14 {
        for i in 0..=(n - 14) {
            if i > 0 && is_ascii_digit_at(bytes, i - 1) {
                continue;
            }
            if i + 14 < n && is_ascii_digit_at(bytes, i + 14) {
                continue;
            }
            let s = &bytes[i..i + 14];
            if s[0].is_ascii_digit()
                && s[1].is_ascii_digit()
                && s[2].is_ascii_digit()
                && s[3] == b'.'
                && s[4].is_ascii_digit()
                && s[5].is_ascii_digit()
                && s[6].is_ascii_digit()
                && s[7] == b'.'
                && s[8].is_ascii_digit()
                && s[9].is_ascii_digit()
                && s[10].is_ascii_digit()
                && s[11] == b'-'
                && s[12].is_ascii_digit()
                && s[13].is_ascii_digit()
            {
                return true;
            }
        }
    }

    // 2) Isolated 11-digit numeric sequence (ignores 4-digit years and 16-digit Lattes IDs).
    let mut i = 0;
    while i < n {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < n && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 11 {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

fn has_phone_pattern(text: &str) -> bool {
    let bytes = text.as_bytes();
    let n = bytes.len();

    // 1) International Brazil prefix: +55 followed by 10 or 11 digits (ignoring spaces/hyphens/parens)
    let mut i = 0;
    while i + 2 < n {
        if &bytes[i..i + 3] == b"+55" {
            let mut j = i + 3;
            let mut digits = 0usize;
            while j < n {
                let b = bytes[j];
                if b.is_ascii_digit() {
                    digits += 1;
                    j += 1;
                } else if matches!(b, b' ' | b'-' | b'(' | b')') {
                    j += 1;
                } else {
                    break;
                }
            }
            if matches!(digits, 10 | 11) {
                return true;
            }
        }
        i += 1;
    }

    // 2) Area code in parens: (DD) followed by 8 or 9 digits (allowing space/hyphen)
    i = 0;
    while i + 3 < n {
        if bytes[i] == b'('
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3] == b')'
        {
            let mut j = i + 4;
            let mut digits = 0usize;
            while j < n {
                let b = bytes[j];
                if b.is_ascii_digit() {
                    digits += 1;
                    j += 1;
                } else if matches!(b, b' ' | b'-') {
                    j += 1;
                } else {
                    break;
                }
            }
            if matches!(digits, 8 | 9) {
                return true;
            }
        }
        i += 1;
    }

    // 3) Hyphenated Brazilian phone: 9NNNN-NNNN (mobile) or DD NNNN-NNNN / DD 9NNNN-NNNN
    for idx in 0..n {
        if bytes[idx] != b'-' {
            continue;
        }
        // Count digits right after '-'
        let mut r = idx + 1;
        while r < n && bytes[r].is_ascii_digit() {
            r += 1;
        }
        let right_digits = r - (idx + 1);
        if right_digits != 4 {
            continue;
        }
        // Count digits immediately before '-'
        let mut l = idx;
        while l > 0 && bytes[l - 1].is_ascii_digit() {
            l -= 1;
        }
        let left_digits = idx - l;
        if left_digits == 5 && bytes[l] == b'9' {
            // 9NNNN-NNNN
            return true;
        }
        if matches!(left_digits, 4 | 5) && l >= 3 && bytes[l - 1] == b' ' {
            // Check preceding 2-digit DDD bounded by non-digit
            let ddd_end = l - 1;
            if ddd_end >= 2
                && bytes[ddd_end - 1].is_ascii_digit()
                && bytes[ddd_end - 2].is_ascii_digit()
                && (ddd_end == 2 || !bytes[ddd_end - 3].is_ascii_digit())
            {
                return true;
            }
        }
    }

    false
}

/// Inspect free-text curation fields for personal data (LGPD barrier — SEP-047).
/// Returns the detected PII kind (`"e-mail"`, `"CPF"`, or `"telefone"`) if present.
pub fn detect_pii_in_text(text: &str) -> Option<&'static str> {
    if text.trim().is_empty() {
        return None;
    }
    if has_email_token(text) {
        return Some("e-mail");
    }
    if has_cpf_pattern(text) {
        return Some("CPF");
    }
    if has_phone_pattern(text) {
        return Some("telefone");
    }
    None
}

/// Validate a curation operation against `horizon_etl` spec 046 allowlist and LGPD rules
/// before publishing `data/curation/horizon_curations.json` (SEP-047 / Issue #7).
pub fn validate_operation_for_etl(op: &CurationOperation) -> Result<(), AppError> {
    if op.op_id.trim().is_empty() {
        return Err(AppError::Validation(
            "Operação de curadoria sem op_id válido.".into(),
        ));
    }
    if op.reason.trim().is_empty() {
        return Err(AppError::Validation(format!(
            "Operação '{}' não possui motivo (reason) preenchido.",
            op.op_id
        )));
    }
    if op.horizon_id.trim().is_empty() {
        return Err(AppError::Validation(format!(
            "Operação '{}' não possui horizon_id associado.",
            op.op_id
        )));
    }

    // LGPD barrier across free-text fields
    if let Some(kind) = detect_pii_in_text(&op.reason) {
        return Err(AppError::Validation(format!(
            "Operação '{}' bloqueada pela barreira LGPD: possível {} detectado no motivo (reason).",
            op.op_id, kind
        )));
    }
    if let Some(nv) = op.new_value.as_deref() {
        if let Some(kind) = detect_pii_in_text(nv) {
            return Err(AppError::Validation(format!(
                "Operação '{}' bloqueada pela barreira LGPD: possível {} detectado em new_value.",
                op.op_id, kind
            )));
        }
    }
    if let Some(ov) = op.old_value.as_deref() {
        if let Some(kind) = detect_pii_in_text(ov) {
            return Err(AppError::Validation(format!(
                "Operação '{}' bloqueada pela barreira LGPD: possível {} detectado em old_value.",
                op.op_id, kind
            )));
        }
    }

    match op.op.as_str() {
        "set_field" => {
            let field = op
                .field
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::Validation(format!(
                        "Operação '{}' do tipo set_field não possui campo (field).",
                        op.op_id
                    ))
                })?;
            let new_value = op
                .new_value
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::Validation(format!(
                        "Operação '{}' ({}.{}) não possui new_value preenchido.",
                        op.op_id, op.entity_type, field
                    ))
                })?;

            match (op.entity_type.as_str(), field) {
                ("person" | "research_group" | "initiative", "campus") => {
                    if !new_value.starts_with("campus:") || new_value.len() <= "campus:".len() {
                        return Err(AppError::Validation(format!(
                            "Operação '{}' ({}.campus) exige um horizon_id de campus no formato 'campus:<slug>' (recebido: '{}').",
                            op.op_id, op.entity_type, new_value
                        )));
                    }
                }
                ("person" | "organization", "name") => {}
                ("initiative", "status") => {
                    if !ALLOWED_INITIATIVE_STATUSES.contains(&new_value) {
                        return Err(AppError::Validation(format!(
                            "Operação '{}' (initiative.status) possui valor '{}' não aceito pelo horizon_etl (permitidos: {}).",
                            op.op_id,
                            new_value,
                            ALLOWED_INITIATIVE_STATUSES.join(", ")
                        )));
                    }
                }
                _ => {
                    return Err(AppError::Validation(format!(
                        "Operação '{}' ({}.{}) não pertence à lista de campos aceitos pelo horizon_etl (spec 046).",
                        op.op_id, op.entity_type, field
                    )));
                }
            }
            Ok(())
        }
        "merge" => {
            if !MERGEABLE_ENTITY_TYPES.contains(&op.entity_type.as_str()) {
                return Err(AppError::Validation(format!(
                    "Operação merge '{}' em '{}' não é aceita pelo horizon_etl (permitidos: person, organization, research_group).",
                    op.op_id, op.entity_type
                )));
            }
            let keep_hid = op
                .keep_horizon_id
                .as_deref()
                .unwrap_or(op.horizon_id.as_str())
                .trim();
            if keep_hid.is_empty() {
                return Err(AppError::Validation(format!(
                    "Operação merge '{}' sem keep_horizon_id válido.",
                    op.op_id
                )));
            }
            let merged = op.merged_horizon_ids.as_deref().unwrap_or(&[]);
            if merged.is_empty() {
                return Err(AppError::Validation(format!(
                    "Operação merge '{}' não possui merged_horizon_ids.",
                    op.op_id
                )));
            }
            let mut seen = std::collections::HashSet::new();
            for hid in merged {
                let h = hid.trim();
                if h.is_empty() || h == keep_hid || !seen.insert(h) {
                    return Err(AppError::Validation(format!(
                        "Operação merge '{}' possui merged_horizon_ids inválidos ou duplicados.",
                        op.op_id
                    )));
                }
            }
            Ok(())
        }
        other => Err(AppError::Validation(format!(
            "Operação '{}' possui tipo '{other}' não suportado pelo horizon_etl.",
            op.op_id
        ))),
    }
}

/// Load all curation operations in deterministic chronological order (`created_at ASC, op_id ASC`).
pub fn load_all_operations_chronological(
    conn: &Connection,
) -> Result<Vec<CurationOperation>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
                merged_horizon_ids_json, reason, author, created_at, status, \
                report_outcome, report_reason, report_source_value \
         FROM hv2_curation_operations \
         ORDER BY created_at ASC, op_id ASC",
    )?;
    let items = stmt
        .query_map([], |r| {
            let op: String = r.get(1)?;
            let horizon_id: String = r.get(3)?;
            let merged_json: Option<String> = r.get(8)?;
            let merged_horizon_ids = merged_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok());
            let keep_horizon_id = if op == "merge" {
                Some(horizon_id.clone())
            } else {
                None
            };
            Ok(CurationOperation {
                op_id: r.get(0)?,
                op,
                entity_type: r.get(2)?,
                horizon_id,
                target_route: r.get(4)?,
                field: r.get(5)?,
                old_value: r.get(6)?,
                new_value: r.get(7)?,
                keep_horizon_id,
                merged_horizon_ids,
                reason: r.get(9)?,
                author: r.get(10)?,
                created_at: r.get(11)?,
                status: r.get(12)?,
                report_outcome: r.get(13)?,
                report_reason: r.get(14)?,
                report_source_value: r.get(15)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(items)
}

fn public_operation_json(op: &CurationOperation) -> Json {
    let author = sanitize_public_author(&op.author);
    if op.op == "merge" {
        let keep_hid = op
            .keep_horizon_id
            .as_deref()
            .unwrap_or(op.horizon_id.as_str());
        let merged = op.merged_horizon_ids.clone().unwrap_or_default();
        serde_json::json!({
            "op_id": op.op_id,
            "op": "merge",
            "entity_type": op.entity_type,
            "keep_horizon_id": keep_hid,
            "merged_horizon_ids": merged,
            "reason": op.reason,
            "author": author,
            "created_at": op.created_at,
        })
    } else {
        serde_json::json!({
            "op_id": op.op_id,
            "op": "set_field",
            "entity_type": op.entity_type,
            "horizon_id": op.horizon_id,
            "field": op.field,
            "old_value": op.old_value,
            "new_value": op.new_value,
            "reason": op.reason,
            "author": author,
            "created_at": op.created_at,
        })
    }
}

/// Human-readable summary of a curation operation for skipped-operation warnings.
fn format_operation_summary(op: &CurationOperation) -> String {
    if op.op == "merge" {
        let keep = op
            .keep_horizon_id
            .as_deref()
            .unwrap_or(op.horizon_id.as_str());
        format!("merge {} ({keep})", op.entity_type)
    } else {
        let field = op.field.as_deref().unwrap_or("?");
        format!("{}.{} ({})", op.entity_type, field, op.horizon_id)
    }
}

/// Validate **only** `pending` operations against spec 046 + LGPD (SEP-052 / Issue #12),
/// partitioning them into `(valid_pending, skipped_invalid)`. Historical operations
/// (`sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`)
/// are never re-validated and never block uploads.
pub fn partition_pending_operations_for_upload(
    local_ops: &[CurationOperation],
) -> (Vec<CurationOperation>, Vec<SkippedCurationOperation>) {
    let mut valid = Vec::new();
    let mut skipped = Vec::new();
    for op in local_ops {
        if op.status != "pending" {
            continue;
        }
        match validate_operation_for_etl(op) {
            Ok(()) => valid.push(op.clone()),
            Err(err) => skipped.push(SkippedCurationOperation {
                op_id: op.op_id.clone(),
                summary: format_operation_summary(op),
                reason: err.to_string(),
            }),
        }
    }
    (valid, skipped)
}

/// Validate all local operations against spec 046 + LGPD, union with any existing
/// remote `data/curation/horizon_curations.json` (deduplicated by `op_id`, local wins),
/// sort deterministically by `(created_at ASC, op_id ASC)`, and serialize as
/// `{"format_version": 1, "operations": [...]}` (SEP-047 / Issue #7).
pub fn build_curations_json(
    local_ops: &[CurationOperation],
    remote_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, AppError> {
    for op in local_ops {
        validate_operation_for_etl(op)?;
    }

    let mut by_id: std::collections::BTreeMap<String, Json> = std::collections::BTreeMap::new();

    if let Some(bytes) = remote_bytes {
        let trimmed = std::str::from_utf8(bytes)
            .map_err(|e| {
                AppError::Validation(format!(
                    "O arquivo remoto horizon_curations.json não é UTF-8 válido: {e}"
                ))
            })?
            .trim();
        if !trimmed.is_empty() {
            let parsed: Json = serde_json::from_str(trimmed).map_err(|e| {
                AppError::Validation(format!(
                    "O arquivo remoto horizon_curations.json possui JSON inválido: {e}"
                ))
            })?;
            let remote_ops = parsed
                .get("operations")
                .and_then(|v| v.as_array())
                .ok_or_else(|| {
                    AppError::Validation(
                        "O arquivo remoto horizon_curations.json não contém o array 'operations'."
                            .into(),
                    )
                })?;
            for item in remote_ops {
                if let Some(op_id) = item
                    .get("op_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    by_id.insert(op_id.to_string(), item.clone());
                }
            }
        }
    }

    for op in local_ops {
        by_id.insert(op.op_id.clone(), public_operation_json(op));
    }

    let mut operations: Vec<Json> = by_id.into_values().collect();
    operations.sort_by(|a, b| {
        let a_ts = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let b_ts = b.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let a_id = a.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
        let b_id = b.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
        (a_ts, a_id).cmp(&(b_ts, b_id))
    });

    let payload = serde_json::json!({
        "format_version": 1,
        "operations": operations,
    });
    let mut out = serde_json::to_vec_pretty(&payload)
        .map_err(|e| AppError::Internal(format!("falha ao serializar horizon_curations.json: {e}")))?;
    out.push(b'\n');
    Ok(out)
}

/// Promote the specified `pending` operations to `sent` after a confirmed GitHub commit.
pub fn mark_operations_sent(
    conn: &mut Connection,
    op_ids: &[String],
) -> Result<usize, AppError> {
    if op_ids.is_empty() {
        return Ok(0);
    }
    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;
    let mut updated = 0usize;
    for op_id in op_ids {
        updated += tx.execute(
            "UPDATE hv2_curation_operations \
             SET status = 'sent', updated_at = ?1 \
             WHERE op_id = ?2 AND status = 'pending'",
            params![now, op_id],
        )?;
    }
    tx.commit()?;
    Ok(updated)
}

/// Allowed `outcome` values returned by `horizon_etl` inside `curation_report.json` (SEP-048).
pub const REPORT_OUTCOMES: &[&str] = &[
    "applied",
    "already_matched",
    "conflict",
    "invalid",
    "missing_record",
    "superseded",
];

fn propagate_horizon_id_alias(
    tx: &rusqlite::Transaction<'_>,
    old_hid: &str,
    new_hid: &str,
    now: &str,
) -> Result<(), AppError> {
    // 1) Update horizon_id on any other open (pending/sent) operation referencing old_hid.
    tx.execute(
        "UPDATE hv2_curation_operations \
         SET horizon_id = ?1, updated_at = ?2 \
         WHERE status IN ('pending', 'sent') AND horizon_id = ?3",
        params![new_hid, now, old_hid],
    )?;

    // 2) Update occurrences inside merged_horizon_ids_json for open merge operations.
    let mut stmt = tx.prepare(
        "SELECT op_id, merged_horizon_ids_json FROM hv2_curation_operations \
         WHERE status IN ('pending', 'sent') AND op = 'merge' AND merged_horizon_ids_json IS NOT NULL",
    )?;
    let rows: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);

    for (op_id, raw_json) in rows {
        if let Ok(mut list) = serde_json::from_str::<Vec<String>>(&raw_json) {
            let mut changed = false;
            for item in &mut list {
                if item == old_hid {
                    *item = new_hid.to_string();
                    changed = true;
                }
            }
            if changed {
                let updated_json = serde_json::to_string(&list).map_err(|e| {
                    AppError::Internal(format!("falha ao serializar merged_horizon_ids: {e}"))
                })?;
                tx.execute(
                    "UPDATE hv2_curation_operations SET merged_horizon_ids_json = ?1, updated_at = ?2 WHERE op_id = ?3",
                    params![updated_json, now, op_id],
                )?;
            }
        }
    }
    Ok(())
}

/// Process `curation_report.json` from the root of `exports_canonical.zip` (SEP-048 / Issue #8):
/// updates `sent` operations matched by `op_id` with their `outcome`, `source_value`/`reason`,
/// and resolves + propagates `resolved_horizon_id` aliases to open (`pending`/`sent`) operations.
pub fn reconcile_curation_report(
    conn: &mut Connection,
    report_bytes: Option<&[u8]>,
) -> Result<CurationImportSummary, AppError> {
    let mut summary = CurationImportSummary::default();
    let Some(bytes) = report_bytes else {
        return Ok(summary);
    };
    summary.report_present = true;

    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.trim(),
        Err(_) => return Ok(summary),
    };
    if text.is_empty() {
        return Ok(summary);
    }

    let parsed: Json = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return Ok(summary),
    };
    let entries = if let Some(arr) = parsed.as_array() {
        arr
    } else if let Some(arr) = parsed.get("results").and_then(|v| v.as_array()) {
        arr
    } else if let Some(arr) = parsed.get("operations").and_then(|v| v.as_array()) {
        arr
    } else {
        return Ok(summary);
    };

    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;

    for entry in entries {
        let Some(op_id) = entry
            .get("op_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(outcome) = entry
            .get("outcome")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|o| REPORT_OUTCOMES.contains(o))
        else {
            continue;
        };

        let existing: Option<(String, String)> = tx
            .query_row(
                "SELECT horizon_id, status FROM hv2_curation_operations WHERE op_id = ?1",
                [op_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        let Some((old_hid, current_status)) = existing else {
            continue;
        };
        if current_status != "sent" {
            continue;
        }

        let source_value = entry.get("source_value").and_then(json_to_optional_string);
        let reason = entry.get("reason").and_then(json_to_optional_string);
        let resolved_hid = entry
            .get("resolved_horizon_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let final_hid = match resolved_hid {
            Some(new_hid) if new_hid != old_hid => {
                summary.aliases_resolved += 1;
                propagate_horizon_id_alias(&tx, &old_hid, new_hid, &now)?;
                new_hid.to_string()
            }
            _ => old_hid,
        };

        tx.execute(
            "UPDATE hv2_curation_operations \
             SET status = ?1, horizon_id = ?2, report_outcome = ?1, \
                 report_reason = ?3, report_source_value = ?4, updated_at = ?5 \
             WHERE op_id = ?6",
            params![outcome, final_hid, reason, source_value, now, op_id],
        )?;

        summary.updated += 1;
        match outcome {
            "applied" => summary.applied += 1,
            "already_matched" => summary.already_matched += 1,
            "conflict" => summary.conflict += 1,
            "invalid" => summary.invalid += 1,
            "missing_record" => summary.missing_record += 1,
            "superseded" => summary.superseded += 1,
            _ => {}
        }
    }

    tx.commit()?;
    Ok(summary)
}

fn find_hv2_row_id_by_horizon_id(
    conn: &Connection,
    route: &str,
    entity_type: &str,
    horizon_id: &str,
) -> Result<Option<(String, i64)>, AppError> {
    let mut candidate_routes: Vec<&str> = vec![route];
    if entity_type == "person" {
        if route != "researchers" {
            candidate_routes.push("researchers");
        }
        if route != "students" {
            candidate_routes.push("students");
        }
    } else if entity_type == "initiative" || entity_type == "advisorship" {
        if route != "initiatives" {
            candidate_routes.push("initiatives");
        }
        if route != "advisorships" {
            candidate_routes.push("advisorships");
        }
    }
    for r in candidate_routes {
        let Ok(def) = registry::by_horizon_v2_route(r) else {
            continue;
        };
        let sql = format!("SELECT id FROM {} WHERE horizon_id = ?1 LIMIT 1", def.table);
        if let Some(id) = conn
            .query_row(&sql, [horizon_id], |row| row.get::<_, i64>(0))
            .optional()?
        {
            return Ok(Some((r.to_string(), id)));
        }
    }
    Ok(None)
}

/// Reapply all open curation operations (`pending`, `sent`, `conflict`) in chronological
/// order onto the freshly imported `hv2_*` tables (SEP-048 / Issue #8, Q1).
/// Never creates new curation operations and safely skips targets missing from the new ZIP.
pub fn reapply_open_operations(conn: &mut Connection) -> Result<(usize, usize), AppError> {
    let all_ops = load_all_operations_chronological(conn)?;
    let mut reapplied = 0usize;
    let mut skipped = 0usize;

    for op in all_ops {
        if !matches!(op.status.as_str(), "pending" | "sent" | "conflict") {
            continue;
        }
        match op.op.as_str() {
            "set_field" => {
                let Some(field) = op.field.as_deref().filter(|f| !f.is_empty() && *f != "id" && *f != "horizon_id") else {
                    skipped += 1;
                    continue;
                };
                let Some((resolved_route, row_id)) =
                    find_hv2_row_id_by_horizon_id(conn, &op.target_route, &op.entity_type, &op.horizon_id)?
                else {
                    skipped += 1;
                    continue;
                };
                let Ok(def) = registry::by_horizon_v2_route(&resolved_route) else {
                    skipped += 1;
                    continue;
                };
                if !def.has_column(field) {
                    skipped += 1;
                    continue;
                }

                let new_raw = if let Some(rel_target) = relational_target_route(field) {
                    let current = crud::hv2_get(conn, &resolved_route, row_id)?;
                    let old_raw = current.get(field).and_then(json_to_optional_string);
                    match resolve_new_relational_value(
                        conn,
                        field,
                        rel_target,
                        op.new_value.as_deref(),
                        old_raw.as_deref(),
                    ) {
                        Ok((_, raw)) => raw,
                        Err(_) => {
                            skipped += 1;
                            continue;
                        }
                    }
                } else {
                    op.new_value.clone()
                };

                let sql = format!("UPDATE {} SET {} = ?1 WHERE id = ?2", def.table, field);
                conn.execute(&sql, params![new_raw, row_id])?;
                reapplied += 1;
            }
            "merge" => {
                let keep_hid = op.keep_horizon_id.as_deref().unwrap_or(&op.horizon_id);
                let Some((resolved_route, keep_id)) =
                    find_hv2_row_id_by_horizon_id(conn, &op.target_route, &op.entity_type, keep_hid)?
                else {
                    skipped += 1;
                    continue;
                };
                let merged_hids = op.merged_horizon_ids.as_deref().unwrap_or(&[]);
                let mut source_ids = vec![keep_id];
                let mut seen = std::collections::HashSet::new();
                seen.insert(keep_id);
                for dup_hid in merged_hids {
                    if let Some((dup_route, dup_id)) =
                        find_hv2_row_id_by_horizon_id(conn, &resolved_route, &op.entity_type, dup_hid)?
                    {
                        if dup_route == resolved_route && seen.insert(dup_id) {
                            source_ids.push(dup_id);
                        }
                    }
                }
                if source_ids.len() < 2 {
                    skipped += 1;
                    continue;
                }
                let keep_rec = crud::hv2_get(conn, &resolved_route, keep_id)?;
                if crate::special::hv2_merge(conn, &resolved_route, &source_ids, &keep_rec).is_ok() {
                    reapplied += 1;
                } else {
                    skipped += 1;
                }
            }
            _ => {
                skipped += 1;
            }
        }
    }

    Ok((reapplied, skipped))
}

/// Full post-import hook for Horizon v2 (`import_horizon_v2_archive`):
/// reconciles `curation_report.json` (if present) and reapplies open (`pending`, `sent`,
/// `conflict`) curation operations locally.
pub fn reconcile_and_reapply_after_import(
    conn: &mut Connection,
    report_bytes: Option<&[u8]>,
) -> Result<CurationImportSummary, AppError> {
    let mut summary = reconcile_curation_report(conn, report_bytes)?;
    let (reapplied, skipped) = reapply_open_operations(conn)?;
    summary.reapplied = reapplied;
    summary.reapply_skipped = skipped;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use serde_json::json;

    fn rec(v: Json) -> Record {
        v.as_object().unwrap().clone()
    }

    fn seed_basic(conn: &Connection) {
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (1, 'Campus Serra', 'campus:serra')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (2, 'Campus Vitória', 'campus:vitoria')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (3, 'Campus Sem ID', NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, campus, horizon_id) VALUES \
             (10, 'João Silva', '{\"id\":1,\"name\":\"Campus Serra\"}', 'person:lattes:0059221043399777')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, horizon_id) VALUES (11, 'Sem Horizon ID', NULL)",
            [],
        )
        .unwrap();
    }

    /// Campos fora da allowlist do horizon_etl (spec 046) ou valores vazios não
    /// podem virar operação: falham na edição, não no envio ao GitHub.
    #[test]
    fn apply_set_field_edit_rejects_empty_etl_values_and_saves_non_etl_locally() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);
        conn.execute(
            "UPDATE hv2_researchers SET classification = 'docente' WHERE id = 10",
            [],
        )
        .unwrap();

        // Alterar `classification` (campo fora da allowlist) salva apenas localmente sem gerar operação.
        let updated_local = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"classification": "tecnico"})),
            "",
            "curador1",
        )
        .unwrap();
        assert_eq!(updated_local["classification"], json!("tecnico"));
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 0);

        // Esvaziar um campo aceito (`name`) continua rejeitado.
        let err_empty = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "  "})),
            "Motivo",
            "curador1",
        )
        .unwrap_err();
        assert!(matches!(err_empty, AppError::Validation(_)));

        // Nada foi gravado e `name` ficou intacto.
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 0);
        let row = crud::hv2_get(&conn, "researchers", 10).unwrap();
        assert_eq!(row["classification"], json!("tecnico"));
        assert_eq!(row["name"], json!("João Silva"));

        // Payload misto (campo fora da allowlist sem mudança + `name` aceito) grava apenas `name`.
        apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"classification": "tecnico", "name": "João da Silva"})),
            "Nome completo",
            "curador1",
        )
        .unwrap();
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 1);
    }

    /// SEP-045 T006: gravação de `set_field` escalar, UUID v4, UTC ISO 8601,
    /// bloqueio sem reason/horizon_id, no-op sem mudança e consolidação `pending`.
    #[test]
    fn apply_set_field_edit_records_validates_and_consolidates_pending_ops() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);

        // Bloqueia sem reason
        let err = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "João da Silva"})),
            "   ",
            "curador1",
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        // Bloqueia quando registro não tem horizon_id
        let err_hid = apply_set_field_edit(
            &mut conn,
            "researchers",
            11,
            &rec(json!({"name": "Alterado"})),
            "Motivo válido",
            "curador1",
        )
        .unwrap_err();
        assert!(matches!(err_hid, AppError::Validation(_)));

        // No-op quando nenhum campo mudou (não cria operação mesmo sem reason)
        let unchanged = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "João Silva"})),
            "",
            "curador1",
        )
        .unwrap();
        assert_eq!(unchanged["name"], json!("João Silva"));
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 0);

        // Primeira edição válida
        let updated = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "João da Silva"})),
            "Nome completo conforme Lattes",
            "curador1",
        )
        .unwrap();
        assert_eq!(updated["name"], json!("João da Silva"));

        let list = list_operations(&conn, None).unwrap();
        assert_eq!(list.items.len(), 1);
        let op = &list.items[0];
        assert_eq!(op.op, "set_field");
        assert_eq!(op.entity_type, "person");
        assert_eq!(op.horizon_id, "person:lattes:0059221043399777");
        assert_eq!(op.field.as_deref(), Some("name"));
        assert_eq!(op.old_value.as_deref(), Some("João Silva"));
        assert_eq!(op.new_value.as_deref(), Some("João da Silva"));
        assert_eq!(op.reason, "Nome completo conforme Lattes");
        assert_eq!(op.author, "curador1");
        assert_eq!(op.status, "pending");
        assert_eq!(op.op_id.len(), 36);
        assert!(op.created_at.ends_with('Z'));

        // Segunda edição no mesmo campo enquanto pending consolida mantendo old_value original ("João Silva")
        apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "João Pedro da Silva"})),
            "Ajuste final",
            "curador2",
        )
        .unwrap();
        let list2 = list_operations(&conn, None).unwrap();
        assert_eq!(list2.items.len(), 1);
        assert_eq!(list2.items[0].old_value.as_deref(), Some("João Silva"));
        assert_eq!(list2.items[0].new_value.as_deref(), Some("João Pedro da Silva"));
        assert_eq!(list2.items[0].reason, "Ajuste final");
        assert_eq!(list2.items[0].author, "curador2");

        // Editar de volta para o valor original remove a operação pending (Q1)
        apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "João Silva"})),
            "Voltando ao original",
            "curador2",
        )
        .unwrap();
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 0);
    }

    /// SEP-045 T013: campos relacionais gravam `horizon_id` em `old_value` e `new_value`,
    /// atualizam o JSON local e bloqueiam destino sem `horizon_id`.
    #[test]
    fn relational_fields_store_horizon_id_and_reject_targets_without_horizon_id() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);

        // Opções relacionais ordenadas por nome
        let opts = list_relational_options(&conn, "campuses").unwrap();
        assert_eq!(opts.len(), 3);
        assert_eq!(opts[0].name, "Campus Sem ID");
        assert_eq!(opts[0].horizon_id, None);
        assert_eq!(opts[1].horizon_id.as_deref(), Some("campus:serra"));
        assert_eq!(opts[2].horizon_id.as_deref(), Some("campus:vitoria"));

        // Rejeita destino sem horizon_id (campus id=3)
        let err = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"campus": "3"})),
            "Tentativa inválida",
            "curador1",
        )
        .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        // Altera campus de campus:serra para campus:vitoria
        let updated = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"campus": "campus:vitoria"})),
            "Lotado no campus Vitória desde 2024",
            "curador1",
        )
        .unwrap();
        let local_campus = updated["campus"].as_str().unwrap();
        assert!(local_campus.contains("Campus Vitória"));
        assert!(local_campus.contains("campus:vitoria"));

        let ops = list_operations(&conn, Some("pending")).unwrap();
        assert_eq!(ops.items.len(), 1);
        assert_eq!(ops.items[0].field.as_deref(), Some("campus"));
        assert_eq!(ops.items[0].old_value.as_deref(), Some("campus:serra"));
        assert_eq!(ops.items[0].new_value.as_deref(), Some("campus:vitoria"));
    }

    /// SEP-045 T018: filtro por status com contadores e desfazer apenas operações `pending`
    /// restaurando `old_raw_value` (inclusive campo relacional).
    #[test]
    fn list_filter_counts_and_undo_pending_restores_original_value() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);

        apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"campus": "campus:vitoria"})),
            "Mudança de campus",
            "curador1",
        )
        .unwrap();

        // Insere uma operação já enviada (`sent`) para testar filtro e bloqueio de undo
        conn.execute(
            "INSERT INTO hv2_curation_operations \
             (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, reason, author, created_at, status, updated_at) \
             VALUES ('op-sent-1', 'set_field', 'person', 'person:lattes:0059221043399777', 'researchers', 'name', 'A', 'B', 'Já enviada', 'curador1', '2026-12-08T10:00:00Z', 'sent', '2026-12-08T10:00:00Z')",
            [],
        )
        .unwrap();

        let all = list_operations(&conn, None).unwrap();
        assert_eq!(all.counts.total, 2);
        assert_eq!(all.counts.pending, 1);
        assert_eq!(all.counts.sent, 1);

        let only_sent = list_operations(&conn, Some("sent")).unwrap();
        assert_eq!(only_sent.items.len(), 1);
        assert_eq!(only_sent.items[0].op_id, "op-sent-1");

        // Desfazer operação `sent` deve falhar
        assert!(matches!(
            undo_pending_operation(&mut conn, "op-sent-1"),
            Err(AppError::Validation(_))
        ));

        // Desfazer operação `pending` restaura o JSON original do campus e remove a operação
        let pending_id = list_operations(&conn, Some("pending")).unwrap().items[0]
            .op_id
            .clone();
        undo_pending_operation(&mut conn, &pending_id).unwrap();

        let after_undo = crud::hv2_get(&conn, "researchers", 10).unwrap();
        assert_eq!(
            after_undo["campus"],
            json!("{\"id\":1,\"name\":\"Campus Serra\"}")
        );
        assert_eq!(list_operations(&conn, Some("pending")).unwrap().items.len(), 0);
        assert!(matches!(
            undo_pending_operation(&mut conn, &pending_id),
            Err(AppError::NotFound)
        ));
    }

    /// SEP-046 T002 / T009 / T011: fusão de duplicatas grava operação `merge` com
    /// `keep_horizon_id` e `merged_horizon_ids`, valida pré-condições (entidade permitida,
    /// motivo obrigatório, `horizon_id` em todos os participantes), preserva
    /// `horizon_ids_canonical.json` / aliases intactos e permite cancelar `merge` `pending`.
    #[test]
    fn apply_merge_with_curation_records_validates_and_cancels_pending_merge() {
        let mut conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, horizon_id) VALUES (1, 'Ada A', 'person:lattes:A')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, horizon_id) VALUES (2, 'Ada B', 'person:lattes:B')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, horizon_id) VALUES (3, 'Ada C', 'person:lattes:C')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, horizon_id) VALUES (4, 'Sem ID', NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (1, 'Serra A', 'campus:a')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (2, 'Serra B', 'campus:b')",
            [],
        )
        .unwrap();

        // Entidade não permitida (`campus`) deve falhar sem alterar hv2_campuses
        assert!(matches!(
            apply_merge_with_curation(
                &mut conn,
                "campuses",
                &[1, 2],
                &rec(json!({"name": "Serra"})),
                "Duplicado",
                "curador1",
            ),
            Err(AppError::Validation(_))
        ));
        assert!(crud::hv2_get(&conn, "campuses", 2).is_ok());

        // Motivo vazio deve falhar sem alterar hv2_researchers
        assert!(matches!(
            apply_merge_with_curation(
                &mut conn,
                "researchers",
                &[1, 2],
                &rec(json!({"name": "Ada Final"})),
                "   ",
                "curador1",
            ),
            Err(AppError::Validation(_))
        ));
        assert!(crud::hv2_get(&conn, "researchers", 2).is_ok());

        // Duplicado sem horizon_id deve falhar sem alterar hv2_researchers
        assert!(matches!(
            apply_merge_with_curation(
                &mut conn,
                "researchers",
                &[1, 4],
                &rec(json!({"name": "Ada Final"})),
                "Duplicado",
                "curador1",
            ),
            Err(AppError::Validation(_))
        ));
        assert!(crud::hv2_get(&conn, "researchers", 4).is_ok());

        // Fusão tripla válida: mantém 1 (A), absorve 2 (B) e 3 (C)
        let merged = apply_merge_with_curation(
            &mut conn,
            "researchers",
            &[1, 2, 3],
            &rec(json!({"name": "Ada Lovelace"})),
            "Mesmo pesquisador em 3 cadastros",
            "curador1",
        )
        .unwrap();
        assert_eq!(merged["name"], json!("Ada Lovelace"));
        assert!(matches!(crud::hv2_get(&conn, "researchers", 2), Err(AppError::NotFound)));
        assert!(matches!(crud::hv2_get(&conn, "researchers", 3), Err(AppError::NotFound)));

        let ops = list_operations(&conn, Some("pending")).unwrap();
        assert_eq!(ops.items.len(), 1);
        let op = &ops.items[0];
        assert_eq!(op.op, "merge");
        assert_eq!(op.entity_type, "person");
        assert_eq!(op.keep_horizon_id.as_deref(), Some("person:lattes:A"));
        assert_eq!(
            op.merged_horizon_ids.as_deref(),
            Some(&["person:lattes:B".to_string(), "person:lattes:C".to_string()][..])
        );
        assert_eq!(op.reason, "Mesmo pesquisador em 3 cadastros");
        assert_eq!(op.author, "curador1");
        assert_eq!(op.status, "pending");

        // Cancelar operação `merge` `pending` remove da fila
        undo_pending_operation(&mut conn, &op.op_id).unwrap();
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 0);
    }

    fn make_set_field_op(
        entity_type: &str,
        horizon_id: &str,
        field: &str,
        old_value: Option<&str>,
        new_value: &str,
        reason: &str,
    ) -> CurationOperation {
        CurationOperation {
            op_id: "11111111-2222-4333-8444-555555555555".into(),
            op: "set_field".into(),
            entity_type: entity_type.into(),
            horizon_id: horizon_id.into(),
            target_route: "researchers".into(),
            field: Some(field.into()),
            old_value: old_value.map(str::to_string),
            new_value: Some(new_value.into()),
            keep_horizon_id: None,
            merged_horizon_ids: None,
            reason: reason.into(),
            author: "admin@admin.com".into(),
            created_at: "2026-12-09T14:00:00Z".into(),
            status: "pending".into(),
            report_outcome: None,
            report_reason: None,
            report_source_value: None,
        }
    }

    #[test]
    fn spec_046_allowlist_accepts_valid_operations_and_rejects_disallowed_ones() {
        // 6 pares set_field aceitos pela spec 046
        assert!(validate_operation_for_etl(&make_set_field_op(
            "person",
            "person:lattes:0059221043399777",
            "campus",
            Some("campus:serra"),
            "campus:vitoria",
            "Transferência de lotação em 2024"
        ))
        .is_ok());
        assert!(validate_operation_for_etl(&make_set_field_op(
            "research_group",
            "research_group:cnpq:1",
            "campus",
            None,
            "campus:serra",
            "Campus confirmado no DGP"
        ))
        .is_ok());
        assert!(validate_operation_for_etl(&make_set_field_op(
            "initiative",
            "initiative:sigpesq:10",
            "campus",
            None,
            "campus:vitoria",
            "Campus corrigido"
        ))
        .is_ok());
        assert!(validate_operation_for_etl(&make_set_field_op(
            "person",
            "person:lattes:0059221043399777",
            "name",
            Some("Ada"),
            "Ada Lovelace",
            "Nome completo conforme Lattes"
        ))
        .is_ok());
        assert!(validate_operation_for_etl(&make_set_field_op(
            "organization",
            "organization:1",
            "name",
            Some("IFES"),
            "Instituto Federal do Espírito Santo",
            "Razão social oficial"
        ))
        .is_ok());
        for st in ALLOWED_INITIATIVE_STATUSES {
            assert!(validate_operation_for_etl(&make_set_field_op(
                "initiative",
                "initiative:sigpesq:10",
                "status",
                Some("Unknown"),
                st,
                "Status atualizado conforme relatório"
            ))
            .is_ok());
        }

        // Rejeições spec 046
        assert!(validate_operation_for_etl(&make_set_field_op(
            "person",
            "person:lattes:0059221043399777",
            "birthday",
            None,
            "1990-01-01",
            "Campo fora da allowlist"
        ))
        .is_err());
        assert!(validate_operation_for_etl(&make_set_field_op(
            "person",
            "person:lattes:0059221043399777",
            "campus",
            None,
            "Campus Vitória",
            "Sem prefixo campus:"
        ))
        .is_err());
        assert!(validate_operation_for_etl(&make_set_field_op(
            "initiative",
            "initiative:sigpesq:10",
            "status",
            None,
            "Ativo",
            "Status fora da lista canônica"
        ))
        .is_err());

        // Merge aceito apenas em person, organization, research_group
        for et in MERGEABLE_ENTITY_TYPES {
            let op = CurationOperation {
                op_id: "22222222-2222-4333-8444-555555555555".into(),
                op: "merge".into(),
                entity_type: (*et).into(),
                horizon_id: format!("{et}:keep"),
                target_route: "researchers".into(),
                field: None,
                old_value: None,
                new_value: None,
                keep_horizon_id: Some(format!("{et}:keep")),
                merged_horizon_ids: Some(vec![format!("{et}:dup1")]),
                reason: "Registros duplicados".into(),
                author: "curador".into(),
                created_at: "2026-12-09T14:00:00Z".into(),
                status: "pending".into(),
                report_outcome: None,
                report_reason: None,
                report_source_value: None,
            };
            assert!(validate_operation_for_etl(&op).is_ok());
        }

        let bad_merge = CurationOperation {
            op_id: "33333333-2222-4333-8444-555555555555".into(),
            op: "merge".into(),
            entity_type: "campus".into(),
            horizon_id: "campus:a".into(),
            target_route: "campuses".into(),
            field: None,
            old_value: None,
            new_value: None,
            keep_horizon_id: Some("campus:a".into()),
            merged_horizon_ids: Some(vec!["campus:b".into()]),
            reason: "Duplicado".into(),
            author: "curador".into(),
            created_at: "2026-12-09T14:00:00Z".into(),
            status: "pending".into(),
            report_outcome: None,
            report_reason: None,
            report_source_value: None,
        };
        assert!(validate_operation_for_etl(&bad_merge).is_err());
    }

    #[test]
    fn lgpd_barrier_blocks_cpf_phone_email_without_false_positives_and_sanitizes_author() {
        // Bloqueia CPF formatado e 11 dígitos isolados
        assert_eq!(detect_pii_in_text("CPF 123.456.789-01 informado"), Some("CPF"));
        assert_eq!(detect_pii_in_text("Doc 12345678901 no cadastro"), Some("CPF"));

        // Bloqueia telefones brasileiros
        assert_eq!(detect_pii_in_text("Contato (27) 99988-7766"), Some("telefone"));
        assert_eq!(detect_pii_in_text("Ligar +55 27 99988-7766"), Some("telefone"));
        assert_eq!(detect_pii_in_text("Tel 27 3348-9200"), Some("telefone"));

        // Bloqueia e-mail
        assert_eq!(detect_pii_in_text("Avisado via maria.silva@ifes.edu.br"), Some("e-mail"));

        // Zero falsos positivos em anos, portarias e IDs Lattes de 16 dígitos
        assert_eq!(detect_pii_in_text("Portaria 123/2024 do campus Serra"), None);
        assert_eq!(detect_pii_in_text("Lattes 0059221043399777 conferido em 2026"), None);
        assert_eq!(detect_pii_in_text("Transferido em 2024 conforme DGP"), None);

        // Validação rejeita operação com PII no reason ou new_value
        assert!(validate_operation_for_etl(&make_set_field_op(
            "person",
            "person:lattes:0059221043399777",
            "name",
            None,
            "Ada Lovelace",
            "Confirmado por telefone (27) 99988-7766"
        ))
        .is_err());

        // Sanitização de author
        assert_eq!(sanitize_public_author("admin@admin.com"), "admin");
        assert_eq!(sanitize_public_author("curador.serra"), "curador.serra");
        assert_eq!(sanitize_public_author("   "), "local");
    }

    #[test]
    fn build_curations_json_unions_remote_sorts_chronologically_and_marks_sent() {
        let mut op_local_late = make_set_field_op(
            "person",
            "person:lattes:0059221043399777",
            "campus",
            Some("campus:serra"),
            "campus:vitoria",
            "Lotação atualizada em 2026",
        );
        op_local_late.op_id = "op-local-2".into();
        op_local_late.created_at = "2026-12-09T15:00:00Z".into();
        op_local_late.author = "admin@admin.com".into();

        let op_local_merge = CurationOperation {
            op_id: "op-local-1".into(),
            op: "merge".into(),
            entity_type: "person".into(),
            horizon_id: "person:lattes:A".into(),
            target_route: "researchers".into(),
            field: None,
            old_value: None,
            new_value: None,
            keep_horizon_id: Some("person:lattes:A".into()),
            merged_horizon_ids: Some(vec!["person:lattes:B".into()]),
            reason: "Duplicata confirmada".into(),
            author: "curador@ifes.edu.br".into(),
            created_at: "2026-12-09T13:00:00Z".into(),
            status: "pending".into(),
            report_outcome: None,
            report_reason: None,
            report_source_value: None,
        };

        let remote = serde_json::json!({
            "format_version": 1,
            "operations": [
                {
                    "op_id": "op-remote-0",
                    "op": "set_field",
                    "entity_type": "organization",
                    "horizon_id": "organization:1",
                    "field": "name",
                    "old_value": "IFES",
                    "new_value": "Instituto Federal",
                    "reason": "Enviado por outro curador",
                    "author": "colega",
                    "created_at": "2026-12-09T10:00:00Z"
                },
                {
                    "op_id": "op-local-1",
                    "op": "merge",
                    "entity_type": "person",
                    "keep_horizon_id": "person:lattes:A",
                    "merged_horizon_ids": ["person:lattes:OLD"],
                    "reason": "Versão antiga",
                    "author": "colega",
                    "created_at": "2026-12-09T13:00:00Z"
                }
            ]
        });
        let remote_bytes = serde_json::to_vec(&remote).unwrap();

        let bytes = build_curations_json(
            &[op_local_late.clone(), op_local_merge.clone()],
            Some(&remote_bytes),
        )
        .unwrap();
        let parsed: Json = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed["format_version"], json!(1));
        let ops = parsed["operations"].as_array().unwrap();
        assert_eq!(ops.len(), 3);
        assert_eq!(ops[0]["op_id"], json!("op-remote-0"));
        assert_eq!(ops[1]["op_id"], json!("op-local-1"));
        // Local prevalece em caso de mesmo op_id
        assert_eq!(ops[1]["merged_horizon_ids"], json!(["person:lattes:B"]));
        assert_eq!(ops[1]["author"], json!("curador"));
        assert_eq!(ops[2]["op_id"], json!("op-local-2"));
        assert_eq!(ops[2]["author"], json!("admin"));
        // Campos internos locais nunca são serializados
        assert!(ops[2].get("status").is_none());
        assert!(ops[2].get("target_route").is_none());

        // Testa mark_operations_sent
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);
        apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"name": "Ada Lovelace"})),
            "Nome completo",
            "admin@admin.com",
        )
        .unwrap();
        let pending = load_all_operations_chronological(&conn).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].status, "pending");
        let ids: Vec<String> = pending.iter().map(|o| o.op_id.clone()).collect();
        let changed = mark_operations_sent(&mut conn, &ids).unwrap();
        assert_eq!(changed, 1);
        let after = load_all_operations_chronological(&conn).unwrap();
        assert_eq!(after[0].status, "sent");
    }

    #[test]
    fn reconcile_curation_report_updates_all_six_outcomes_and_propagates_aliases() {
        let mut conn = db::open_in_memory().unwrap();
        let insert_op = |c: &Connection, id: &str, hid: &str, status: &str| {
            c.execute(
                "INSERT INTO hv2_curation_operations \
                 (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
                  reason, author, created_at, status, updated_at) \
                 VALUES (?1, 'set_field', 'person', ?2, 'researchers', 'name', 'Old', 'New', \
                         'Motivo', 'admin', '2026-12-09T14:00:00Z', ?3, '2026-12-09T14:00:00Z')",
                params![id, hid, status],
            )
            .unwrap();
        };

        insert_op(&conn, "op-1", "person:lattes:old-1", "sent");
        insert_op(&conn, "op-2", "person:lattes:2", "sent");
        insert_op(&conn, "op-3", "person:lattes:3", "sent");
        insert_op(&conn, "op-4", "person:lattes:4", "sent");
        insert_op(&conn, "op-5", "person:lattes:5", "sent");
        insert_op(&conn, "op-6", "person:lattes:6", "sent");
        // Operação pending apontando para o mesmo horizon_id antigo de op-1 deve receber o alias propagado
        insert_op(&conn, "op-pending-alias", "person:lattes:old-1", "pending");

        // Relatório ausente -> report_present = false, zero alterações
        let none_summary = reconcile_curation_report(&mut conn, None).unwrap();
        assert!(!none_summary.report_present);
        assert_eq!(none_summary.updated, 0);

        let report = serde_json::json!({
            "format_version": 1,
            "results": [
                {
                    "op_id": "op-1",
                    "outcome": "applied",
                    "resolved_horizon_id": "person:lattes:canonical-1"
                },
                { "op_id": "op-2", "outcome": "already_matched" },
                { "op_id": "op-3", "outcome": "conflict", "source_value": "campus:colatina" },
                { "op_id": "op-4", "outcome": "invalid", "reason": "Valor rejeitado pelo ETL" },
                { "op_id": "op-5", "outcome": "missing_record" },
                { "op_id": "op-6", "outcome": "superseded" },
                { "op_id": "op-unknown-from-other-curator", "outcome": "applied" }
            ]
        });
        let bytes = serde_json::to_vec(&report).unwrap();
        let summary = reconcile_curation_report(&mut conn, Some(&bytes)).unwrap();

        assert!(summary.report_present);
        assert_eq!(summary.updated, 6);
        assert_eq!(summary.applied, 1);
        assert_eq!(summary.already_matched, 1);
        assert_eq!(summary.conflict, 1);
        assert_eq!(summary.invalid, 1);
        assert_eq!(summary.missing_record, 1);
        assert_eq!(summary.superseded, 1);
        assert_eq!(summary.aliases_resolved, 1);

        let listed = list_operations(&conn, None).unwrap();
        assert_eq!(listed.counts.pending, 1);
        assert_eq!(listed.counts.sent, 0);
        assert_eq!(listed.counts.applied, 1);
        assert_eq!(listed.counts.already_matched, 1);
        assert_eq!(listed.counts.conflict, 1);
        assert_eq!(listed.counts.invalid, 1);
        assert_eq!(listed.counts.missing_record, 1);
        assert_eq!(listed.counts.superseded, 1);

        let by_id = |id: &str| listed.items.iter().find(|o| o.op_id == id).unwrap();
        assert_eq!(by_id("op-1").horizon_id, "person:lattes:canonical-1");
        // Alias propagado para operação pending!
        assert_eq!(by_id("op-pending-alias").horizon_id, "person:lattes:canonical-1");
        assert_eq!(by_id("op-3").status, "conflict");
        assert_eq!(by_id("op-3").report_source_value.as_deref(), Some("campus:colatina"));
        assert_eq!(by_id("op-4").status, "invalid");
        assert_eq!(by_id("op-4").report_reason.as_deref(), Some("Valor rejeitado pelo ETL"));
    }

    #[test]
    fn reapply_open_operations_reapplies_pending_sent_and_conflict_including_relational_and_merge() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, horizon_id) VALUES (12, 'Ada Dup', 'person:lattes:dup12')",
            [],
        )
        .unwrap();

        // 1) set_field relacional pending (campus -> campus:vitoria)
        conn.execute(
            "INSERT INTO hv2_curation_operations \
             (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
              reason, author, created_at, status, updated_at) \
             VALUES ('op-rel', 'set_field', 'person', 'person:lattes:0059221043399777', 'researchers', \
                     'campus', 'campus:serra', 'campus:vitoria', 'Mudou campus', 'admin', \
                     '2026-12-09T10:00:00Z', 'pending', '2026-12-09T10:00:00Z')",
            [],
        )
        .unwrap();
        // 2) set_field escalar em conflict (mantém correção ativa — Q1)
        conn.execute(
            "INSERT INTO hv2_curation_operations \
             (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
              reason, author, created_at, status, report_outcome, report_source_value, updated_at) \
             VALUES ('op-conf', 'set_field', 'person', 'person:lattes:0059221043399777', 'researchers', \
                     'name', 'Ada', 'Ada Lovelace', 'Nome oficial', 'admin', \
                     '2026-12-09T11:00:00Z', 'conflict', 'conflict', 'Ada Byron', '2026-12-09T11:00:00Z')",
            [],
        )
        .unwrap();
        // 3) merge sent (ainda em PR aberto)
        conn.execute(
            "INSERT INTO hv2_curation_operations \
             (op_id, op, entity_type, horizon_id, target_route, merged_horizon_ids_json, \
              reason, author, created_at, status, updated_at) \
             VALUES ('op-merge', 'merge', 'person', 'person:lattes:0059221043399777', 'researchers', \
                     '[\"person:lattes:dup12\"]', 'Duplicata', 'admin', \
                     '2026-12-09T12:00:00Z', 'sent', '2026-12-09T12:00:00Z')",
            [],
        )
        .unwrap();
        // 4) operação pending para registro ausente no novo ZIP -> skipped sem erro
        conn.execute(
            "INSERT INTO hv2_curation_operations \
             (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
              reason, author, created_at, status, updated_at) \
             VALUES ('op-missing', 'set_field', 'person', 'person:lattes:nao-existe', 'researchers', \
                     'name', 'X', 'Y', 'Teste', 'admin', \
                     '2026-12-09T13:00:00Z', 'pending', '2026-12-09T13:00:00Z')",
            [],
        )
        .unwrap();
        // 5) operação applied não deve ser reaplicada
        conn.execute(
            "INSERT INTO hv2_curation_operations \
             (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, \
              reason, author, created_at, status, updated_at) \
             VALUES ('op-applied', 'set_field', 'person', 'person:lattes:0059221043399777', 'researchers', \
                     'name', 'Ada', 'NAO DEVE APLICAR', 'Já aplicado', 'admin', \
                     '2026-12-09T14:00:00Z', 'applied', '2026-12-09T14:00:00Z')",
            [],
        )
        .unwrap();

        let (reapplied, skipped) = reapply_open_operations(&mut conn).unwrap();
        assert_eq!(reapplied, 3);
        assert_eq!(skipped, 1);

        let rec = crud::hv2_get(&conn, "researchers", 10).unwrap();
        assert_eq!(rec["name"], json!("Ada Lovelace"));
        let campus_str = rec["campus"].as_str().unwrap();
        assert!(campus_str.contains("campus:vitoria"));
        assert!(matches!(crud::hv2_get(&conn, "researchers", 12), Err(AppError::NotFound)));
    }

    #[test]
    fn apply_set_field_edit_uses_horizon_id_entity_type_and_keeps_advisorship_local_only() {
        assert_eq!(
            entity_type_from_horizon_id("initiative:sigpesq-pj:3521"),
            Some("initiative")
        );
        assert_eq!(
            entity_type_from_horizon_id("advisorship:sigpesq-pt:5016-2210"),
            Some("advisorship")
        );
        assert_eq!(entity_type_from_horizon_id("invalid"), None);

        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);

        // Projeto exibido na tabela hv2_advisorships tem horizon_id initiative:*
        conn.execute(
            "INSERT INTO hv2_advisorships (id, name, status, horizon_id) \
             VALUES (3521, 'Projeto Orientado', 'Active', 'initiative:sigpesq-pj:3521')",
            [],
        )
        .unwrap();
        // Orientação em hv2_initiatives tem horizon_id advisorship:*
        conn.execute(
            "INSERT INTO hv2_initiatives (id, name, status, horizon_id) \
             VALUES (5016, 'Orientacao PIBIC', 'Active', 'advisorship:sigpesq-pt:5016-2210')",
            [],
        )
        .unwrap();

        // 1) Editar status em hv2_advisorships #3521 grava operação com entity_type = "initiative"
        apply_set_field_edit(
            &mut conn,
            "advisorships",
            3521,
            &rec(json!({"status": "Concluded"})),
            "Projeto encerrado em 2026",
            "admin",
        )
        .unwrap();

        let ops = list_operations(&conn, None).unwrap();
        assert_eq!(ops.items.len(), 1);
        assert_eq!(ops.items[0].entity_type, "initiative");
        assert_eq!(ops.items[0].horizon_id, "initiative:sigpesq-pj:3521");
        assert!(validate_operation_for_etl(&ops.items[0]).is_ok());

        // 2) Editar status em hv2_initiatives #5016 (advisorship:*) salva apenas localmente sem reason nem op
        let updated_adv = apply_set_field_edit(
            &mut conn,
            "initiatives",
            5016,
            &rec(json!({"status": "Concluded"})),
            "",
            "admin",
        )
        .unwrap();
        assert_eq!(updated_adv["status"], json!("Concluded"));
        let ops_after = list_operations(&conn, None).unwrap();
        assert_eq!(ops_after.items.len(), 1);
    }

    /// SEP-052 T003: edição isolada de campo não aceito (`person.resume`) atualiza a base local
    /// sem exigir `reason` e sem gravar operação; edição mista (`campus` + `resume`) grava apenas `campus`.
    #[test]
    fn apply_set_field_edit_non_etl_field_updates_locally_and_mixed_records_only_etl_op() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);

        // 1) Somente `resume` (não aceito pelo horizon_etl) sem reason
        let updated_resume = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"resume": "Pesquisador em IA aplicada"})),
            "",
            "curador1",
        )
        .unwrap();
        assert_eq!(updated_resume["resume"], json!("Pesquisador em IA aplicada"));
        assert_eq!(list_operations(&conn, None).unwrap().items.len(), 0);

        // 2) Misto: `campus` (aceito) + `resume` (não aceito) com reason
        let updated_mixed = apply_set_field_edit(
            &mut conn,
            "researchers",
            10,
            &rec(json!({"campus": "campus:vitoria", "resume": "Novo resumo local"})),
            "Lotado em Vitória",
            "curador1",
        )
        .unwrap();
        assert_eq!(updated_mixed["resume"], json!("Novo resumo local"));
        let ops = list_operations(&conn, None).unwrap();
        assert_eq!(ops.items.len(), 1);
        assert_eq!(ops.items[0].field.as_deref(), Some("campus"));
        assert_eq!(ops.items[0].new_value.as_deref(), Some("campus:vitoria"));
    }

    /// SEP-052 T007: `partition_pending_operations_for_upload` valida exclusivamente operações
    /// `pending`, separando válidas de inválidas (spec 046 / LGPD) e ignorando históricas.
    #[test]
    fn partition_pending_operations_for_upload_isolates_invalid_and_ignores_historical() {
        let make = |op_id: &str, field: &str, new_val: &str, reason: &str, status: &str| {
            CurationOperation {
                op_id: op_id.into(),
                op: "set_field".into(),
                entity_type: "person".into(),
                horizon_id: "person:lattes:1".into(),
                target_route: "researchers".into(),
                field: Some(field.into()),
                old_value: Some("old".into()),
                new_value: Some(new_val.into()),
                keep_horizon_id: None,
                merged_horizon_ids: None,
                reason: reason.into(),
                author: "admin".into(),
                created_at: "2026-12-10T10:00:00Z".into(),
                status: status.into(),
                report_outcome: None,
                report_reason: None,
                report_source_value: None,
            }
        };

        let ops = vec![
            make("p-ok-1", "name", "Ada Lovelace", "Nome completo", "pending"),
            make("p-ok-2", "campus", "campus:serra", "Lotação", "pending"),
            make("p-bad-field", "resume", "Texto", "Motivo", "pending"),
            make("p-bad-lgpd", "name", "Ada", "CPF 123.456.789-01", "pending"),
            make("h-sent", "resume", "Texto", "Histórica sent", "sent"),
            make("h-applied", "resume", "Texto", "Histórica applied", "applied"),
            make("h-invalid", "resume", "Texto", "Histórica invalid", "invalid"),
        ];

        let (valid, skipped) = partition_pending_operations_for_upload(&ops);
        assert_eq!(valid.len(), 2);
        assert_eq!(valid[0].op_id, "p-ok-1");
        assert_eq!(valid[1].op_id, "p-ok-2");

        assert_eq!(skipped.len(), 2);
        assert_eq!(skipped[0].op_id, "p-bad-field");
        assert!(skipped[0].summary.contains("person.resume"));
        assert_eq!(skipped[1].op_id, "p-bad-lgpd");
        assert!(skipped[1].reason.contains("LGPD"));
    }

    /// SEP-052 T013: `undo_pending_operation` permite descartar operações `invalid`
    /// removendo apenas o registro da fila local sem alterar `hv2_*`, enquanto `sent` continua bloqueado.
    #[test]
    fn undo_pending_operation_discards_invalid_without_modifying_hv2_table() {
        let mut conn = db::open_in_memory().unwrap();
        seed_basic(&conn);

        conn.execute_batch(
            "INSERT INTO hv2_curation_operations
             (op_id, op, entity_type, horizon_id, target_route, field, old_value, new_value, old_raw_value, reason, author, created_at, status, updated_at)
             VALUES
             ('op-inv-1', 'set_field', 'person', 'person:lattes:0059221043399777', 'researchers', 'name', 'João Silva', 'Outro', 'João Original', 'Rejeitada', 'admin', '2026-12-10T10:00:00Z', 'invalid', '2026-12-10T10:00:00Z'),
             ('op-sent-1', 'set_field', 'person', 'person:lattes:0059221043399777', 'researchers', 'name', 'João Silva', 'Outro', NULL, 'Enviada', 'admin', '2026-12-10T10:01:00Z', 'sent', '2026-12-10T10:01:00Z');",
        )
        .unwrap();

        undo_pending_operation(&mut conn, "op-inv-1").unwrap();

        let ops = list_operations(&conn, None).unwrap();
        assert_eq!(ops.items.len(), 1);
        assert_eq!(ops.items[0].op_id, "op-sent-1");

        // hv2_researchers não foi revertida para 'João Original'
        let row = crud::hv2_get(&conn, "researchers", 10).unwrap();
        assert_eq!(row["name"], json!("João Silva"));

        // `sent` continua rejeitada
        assert!(matches!(
            undo_pending_operation(&mut conn, "op-sent-1"),
            Err(AppError::Validation(_))
        ));
    }
}
