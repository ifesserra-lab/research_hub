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

/// Entity types accepted by `horizon_etl` (spec 046) for `merge` operations (SEP-046).
pub const MERGEABLE_ENTITY_TYPES: &[&str] = &["person", "organization", "research_group"];

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct CurationStatusCounts {
    pub total: usize,
    pub pending: usize,
    pub sent: usize,
    pub applied: usize,
    pub conflict: usize,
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
    let entity_type = def.horizon_entity_type().ok_or_else(|| {
        AppError::Validation(format!("Entidade '{route}' não suporta curadoria por horizon_id."))
    })?;

    // Load current record (returns NotFound if missing).
    let current = crud::hv2_get(conn, route, id)?;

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

    // FR-003: reason is mandatory whenever at least one field changed.
    let reason_trimmed = reason.trim();
    if reason_trimmed.is_empty() {
        return Err(AppError::Validation(
            "O motivo da correção (reason) é obrigatório.".into(),
        ));
    }

    // FR-008: record must have a horizon_id.
    let horizon_id = current
        .get("horizon_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(
                "Este registro não possui horizon_id associado e não pode gerar operação de curadoria."
                    .into(),
            )
        })?
        .to_string();

    let author_clean = author.trim();
    let author_value = if author_clean.is_empty() {
        "local"
    } else {
        author_clean
    };

    let now = now_utc_iso8601(conn)?;
    let tx = conn.transaction()?;

    // 1) Update local hv2_* row with the new raw values.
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

    // 2) Record or consolidate pending set_field operations.
    for change in &changes {
        let existing: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT op_id, old_value FROM hv2_curation_operations \
                 WHERE op = 'set_field' AND entity_type = ?1 AND horizon_id = ?2 \
                 AND field = ?3 AND status = 'pending' LIMIT 1",
                params![entity_type, horizon_id, change.field],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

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
                "conflict" => counts.conflict += n,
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

    if status != "pending" {
        return Err(AppError::Validation(format!(
            "Apenas operações pendentes podem ser desfeitas (status atual: '{status}')."
        )));
    }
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
}
