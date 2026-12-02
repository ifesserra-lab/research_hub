//! Merge and link (SEP-020).
//!
//! Both operations are ported with fixes. Merge becomes transactional; link is
//! implemented for the first time — the Python version calls
//! `BaseRepository.save`, which does not exist, so every link that actually had
//! something to append raised AttributeError and returned a 500.

use crate::crud::{self, Record};
use crate::error::AppError;
use crate::registry;
use rusqlite::Connection;
use serde_json::{json, Value as Json};

/// Which parent column receives a child of this type.
///
/// The frontend route and the column often differ (`groups` links into
/// `research_groups`), the same divergence the registry centralizes elsewhere.
fn target_column(child_route: &str) -> &str {
    match child_route {
        "groups" => "research_groups",
        other => other,
    }
}

/// The two table families share routes, references and merge rules; only the
/// physical tables differ (`researchers` vs `hv2_researchers`).
#[derive(Clone, Copy)]
enum Family {
    Legacy,
    HorizonV2,
}

impl Family {
    fn def(self, route: &str) -> Result<&'static registry::EntityDef, AppError> {
        match self {
            Family::Legacy => registry::by_route(route),
            Family::HorizonV2 => registry::by_horizon_v2_route(route),
        }
    }

    fn get(self, conn: &Connection, route: &str, id: i64) -> Result<Record, AppError> {
        match self {
            Family::Legacy => crud::get(conn, route, id),
            Family::HorizonV2 => crud::hv2_get(conn, route, id),
        }
    }

    fn update(self, conn: &Connection, route: &str, id: i64, payload: &Record) -> Result<Record, AppError> {
        match self {
            Family::Legacy => crud::update(conn, route, id, payload),
            Family::HorizonV2 => crud::hv2_update(conn, route, id, payload),
        }
    }

    fn delete(self, conn: &Connection, route: &str, id: i64) -> Result<(), AppError> {
        match self {
            Family::Legacy => crud::delete(conn, route, id),
            Family::HorizonV2 => crud::hv2_delete(conn, route, id),
        }
    }
}

/// Merge several records into the first, then remove the rest.
///
/// One transaction: the Python version saves the primary and then deletes the
/// others in independent calls, so a failure in between leaves orphans.
pub fn merge(
    conn: &mut Connection,
    route: &str,
    source_ids: &[i64],
    resolved: &Record,
) -> Result<Record, AppError> {
    merge_in(Family::Legacy, conn, route, source_ids, resolved)
}

/// Merge several records in Horizon v2 (`hv2_*` tables) into the first, then remove the rest (SEP-039).
pub fn hv2_merge(
    conn: &mut Connection,
    route: &str,
    source_ids: &[i64],
    resolved: &Record,
) -> Result<Record, AppError> {
    merge_in(Family::HorizonV2, conn, route, source_ids, resolved)
}

/// SEP-031: B-04 (resolver field from the registry), B-04b (union of link
/// lists), B-09 / FR-016 (references redirected to the primary) and FR-017
/// (at least two distinct ids). Every check runs before the transaction opens,
/// so a refused merge changes nothing.
fn merge_in(
    family: Family,
    conn: &mut Connection,
    route: &str,
    source_ids: &[i64],
    resolved: &Record,
) -> Result<Record, AppError> {
    let def = family.def(route)?;

    if source_ids.len() < 2 {
        return Err(AppError::Validation("Selecione pelo menos dois registros para fundir.".into()));
    }
    let distinct: std::collections::HashSet<i64> = source_ids.iter().copied().collect();
    if distinct.len() != source_ids.len() {
        return Err(AppError::Validation(
            "A fusão recebeu o mesmo registro mais de uma vez; nada foi alterado.".into(),
        ));
    }

    let resolver = def.resolver_column().ok_or_else(|| {
        AppError::Validation(format!(
            "'{}' não tem campo de nome ou título; a fusão não está disponível para esta entidade.",
            def.table
        ))
    })?;
    let value = resolved
        .get(resolver)
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            AppError::Validation(format!("Informe o valor final de '{resolver}' para a fusão."))
        })?
        .to_string();

    let (&primary, rest) = source_ids.split_first().expect("len >= 2");
    let primary_row = family.get(conn, route, primary)?;
    let mut duplicates = Vec::new();
    for id in rest {
        // A source that is already gone is not a reason to abort the merge.
        match family.get(conn, route, *id) {
            Ok(row) => duplicates.push(row),
            Err(AppError::NotFound) => {}
            Err(e) => return Err(e),
        }
    }

    let mut payload = Record::new();
    payload.insert(resolver.to_string(), Json::String(value.clone()));
    for column in registry::LINK_LIST_COLUMNS.iter().copied().filter(|c| def.has_column(c)) {
        if let Some(text) = union_lists(&primary_row, &duplicates, column)? {
            payload.insert(column.to_string(), Json::String(text));
        }
    }

    let tx = conn.transaction()?;
    let merged = family.update(&tx, route, primary, &payload)?;
    for id in rest {
        match family.delete(&tx, route, *id) {
            Ok(()) | Err(AppError::NotFound) => {}
            Err(e) => return Err(e),
        }
    }
    let absorbed: std::collections::HashSet<i64> = rest.iter().copied().collect();
    for reference in registry::references_to(route) {
        redirect(family, &tx, reference, &absorbed, primary, &value)?;
    }
    let merged = if registry::references_to(route).any(|r| r.from == route) {
        family.get(&tx, route, primary)? // a self-reference may have just changed the primary
    } else {
        merged
    };
    tx.commit()?;
    Ok(merged)
}

fn json_list(row: &Record, column: &str) -> Vec<Json> {
    row.get(column)
        .and_then(Json::as_str)
        .and_then(|s| serde_json::from_str::<Json>(s).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// What makes two link items the same link: the id when there is one
/// (`person_id` in initiative teams), the whole item otherwise.
fn link_identity(item: &Json) -> Json {
    for key in ["id", "person_id"] {
        if let Some(id) = item.get(key).filter(|v| !v.is_null()) {
            return json!({ key: id });
        }
    }
    item.clone()
}

/// The primary's list followed by the duplicates' links it lacks. `None` when
/// nothing would change, so an untouched column keeps its exact original text.
fn union_lists(primary: &Record, duplicates: &[Record], column: &str) -> Result<Option<String>, AppError> {
    let mut items = json_list(primary, column);
    let before = items.len();
    let mut seen: Vec<Json> = items.iter().map(link_identity).collect();
    for dup in duplicates {
        for item in json_list(dup, column) {
            let identity = link_identity(&item);
            if !seen.contains(&identity) {
                seen.push(identity);
                items.push(item);
            }
        }
    }
    if items.len() == before {
        return Ok(None);
    }
    Ok(Some(serde_json::to_string(&items)?))
}

fn as_id(v: &Json) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

enum Rewrite {
    Unchanged,
    Set(String),
}

/// Point every reference to an absorbed id at the primary (FR-016).
fn redirect(
    family: Family,
    tx: &Connection,
    reference: &registry::Reference,
    absorbed: &std::collections::HashSet<i64>,
    primary: i64,
    label: &str,
) -> Result<(), AppError> {
    let from = family.def(reference.from)?;
    let self_reference = reference.from == reference.target;
    // Table and column come from the registry, never from the caller.
    let rows: Vec<(i64, String)> = {
        let mut stmt = tx.prepare(&format!(
            "SELECT id, {col} FROM {table} WHERE {col} IS NOT NULL AND {col} != ''",
            col = reference.column,
            table = from.table
        ))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    for (row_id, text) in rows {
        let outcome = rewrite(&text, reference, absorbed, primary, label);
        let value = match outcome {
            Rewrite::Unchanged => continue,
            // A row never points at itself: the primary's own parent_id that
            // named a duplicate is cleared instead.
            Rewrite::Set(v) if self_reference && row_id == primary && v == primary.to_string() => None,
            Rewrite::Set(v) => Some(v),
        };
        tx.execute(
            &format!("UPDATE {} SET {} = ?1 WHERE id = ?2", from.table, reference.column),
            rusqlite::params![value, row_id],
        )?;
    }
    Ok(())
}

fn rewrite(
    text: &str,
    reference: &registry::Reference,
    absorbed: &std::collections::HashSet<i64>,
    primary: i64,
    label: &str,
) -> Rewrite {
    // Retarget one link object in place; true when it pointed at an absorbed id.
    let retarget = |obj: &mut serde_json::Map<String, Json>| -> bool {
        match obj.get(reference.key).and_then(as_id) {
            Some(id) if absorbed.contains(&id) => {
                obj.insert(reference.key.to_string(), json!(primary));
                if let Some(l) = reference.label {
                    if obj.contains_key(l) {
                        obj.insert(l.to_string(), Json::String(label.to_string()));
                    }
                }
                true
            }
            _ => false,
        }
    };

    match serde_json::from_str::<Json>(text) {
        Ok(Json::Array(items)) => {
            let mut changed = false;
            let mut kept: Vec<Json> = Vec::with_capacity(items.len());
            let mut primary_seen = false;
            for mut item in items {
                if let Some(obj) = item.as_object_mut() {
                    changed |= retarget(obj);
                    if obj.get(reference.key).and_then(as_id) == Some(primary) {
                        if primary_seen {
                            changed = true;
                            continue; // already linked to the primary: no duplicate
                        }
                        primary_seen = true;
                    }
                }
                kept.push(item);
            }
            match changed {
                true => serde_json::to_string(&kept).map(Rewrite::Set).unwrap_or(Rewrite::Unchanged),
                false => Rewrite::Unchanged,
            }
        }
        Ok(Json::Object(mut obj)) => match retarget(&mut obj) {
            true => Rewrite::Set(Json::Object(obj).to_string()),
            false => Rewrite::Unchanged,
        },
        Ok(other) => match as_id(&other) {
            Some(id) if absorbed.contains(&id) => Rewrite::Set(primary.to_string()),
            _ => Rewrite::Unchanged,
        },
        Err(_) => match text.trim().parse::<i64>() {
            Ok(id) if absorbed.contains(&id) => Rewrite::Set(primary.to_string()),
            _ => Rewrite::Unchanged,
        },
    }
}

/// Append a child reference to the parent's JSON array column.
pub fn link(
    conn: &Connection,
    parent_route: &str,
    parent_id: i64,
    child_route: &str,
    child_id: i64,
) -> Result<Record, AppError> {
    let parent_def = registry::by_route(parent_route)?;
    let child_def = registry::by_route(child_route)?;

    let parent = crud::get(conn, parent_route, parent_id)?;
    let child = crud::get(conn, child_route, child_id)?;

    let column = target_column(child_route);
    if !parent_def.has_column(column) {
        return Err(AppError::InvalidColumn(format!(
            "Operação inválida: Não é possível vincular '{}' diretamente a '{}'.",
            child_def.table, parent_def.table
        )));
    }

    // A column that is null, empty or holds something other than an array is
    // treated as an empty list, exactly as the Python fallback does.
    let mut items: Vec<Json> = parent
        .get(column)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .and_then(|s| serde_json::from_str::<Json>(s).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();

    if items
        .iter()
        .any(|r| r.get("id").and_then(|i| i.as_i64()) == Some(child_id))
    {
        return Ok(parent); // already linked; not an error
    }

    let label = child
        .get("name")
        .or_else(|| child.get("title"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{child_route} {child_id}"));

    items.push(json!({ "id": child_id, "name": label }));

    let mut payload = Record::new();
    payload.insert(column.to_string(), Json::String(serde_json::to_string(&items)?));
    crud::update(conn, parent_route, parent_id, &payload)
}

/// Append a child reference to the parent's JSON array column in Horizon v2 (`hv2_*` tables) (SEP-039).
pub fn hv2_link(
    conn: &Connection,
    parent_route: &str,
    parent_id: i64,
    child_route: &str,
    child_id: i64,
) -> Result<Record, AppError> {
    let parent_def = registry::by_horizon_v2_route(parent_route)?;
    let child_def = registry::by_horizon_v2_route(child_route)?;

    let parent = crud::hv2_get(conn, parent_route, parent_id)?;
    let child = crud::hv2_get(conn, child_route, child_id)?;

    let column = target_column(child_route);
    if !parent_def.has_column(column) {
        return Err(AppError::InvalidColumn(format!(
            "Operação inválida: Não é possível vincular '{}' diretamente a '{}'.",
            child_def.table, parent_def.table
        )));
    }

    let mut items: Vec<Json> = parent
        .get(column)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .and_then(|s| serde_json::from_str::<Json>(s).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();

    if items
        .iter()
        .any(|r| r.get("id").and_then(|i| i.as_i64()) == Some(child_id))
    {
        return Ok(parent);
    }

    let label = child
        .get("name")
        .or_else(|| child.get("title"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{child_route} {child_id}"));

    items.push(json!({ "id": child_id, "name": label }));

    let mut payload = Record::new();
    payload.insert(column.to_string(), Json::String(serde_json::to_string(&items)?));
    crud::hv2_update(conn, parent_route, parent_id, &payload)
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Internal(format!("JSON inválido: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn seeded() -> Connection {
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO researchers (id, name, research_groups) VALUES (1, 'Ana', NULL)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO research_groups (id, name) VALUES (7, 'Grupo A')", [])
            .unwrap();
        conn.execute("INSERT INTO research_groups (id, name) VALUES (8, 'Grupo B')", [])
            .unwrap();
        conn
    }

    fn groups_of(conn: &Connection, id: i64) -> Vec<Json> {
        let r = crud::get(conn, "researchers", id).unwrap();
        serde_json::from_str(r["research_groups"].as_str().unwrap()).unwrap()
    }

    /// The bug: this path always failed in Python. It must work here.
    #[test]
    fn link_appends_child_to_empty_column() {
        let conn = seeded();
        link(&conn, "researchers", 1, "groups", 7).unwrap();

        let items = groups_of(&conn, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], 7);
        assert_eq!(items[0]["name"], "Grupo A", "o rótulo vem do nome do filho");
    }

    #[test]
    fn link_appends_without_dropping_existing() {
        let conn = seeded();
        link(&conn, "researchers", 1, "groups", 7).unwrap();
        link(&conn, "researchers", 1, "groups", 8).unwrap();
        assert_eq!(groups_of(&conn, 1).len(), 2);
    }

    #[test]
    fn link_is_idempotent() {
        let conn = seeded();
        link(&conn, "researchers", 1, "groups", 7).unwrap();
        link(&conn, "researchers", 1, "groups", 7).unwrap();
        assert_eq!(groups_of(&conn, 1).len(), 1, "vincular duas vezes não duplica");
    }

    /// `groups` on the route, `research_groups` in the column.
    #[test]
    fn link_maps_route_to_column() {
        let conn = seeded();
        let parent = link(&conn, "researchers", 1, "groups", 7).unwrap();
        assert!(parent["research_groups"].as_str().unwrap().contains("\"id\":7"));
    }

    #[test]
    fn link_recovers_from_corrupted_column() {
        let conn = seeded();
        conn.execute("UPDATE researchers SET research_groups = 'nao e json' WHERE id = 1", [])
            .unwrap();
        link(&conn, "researchers", 1, "groups", 7).unwrap();
        assert_eq!(groups_of(&conn, 1).len(), 1, "conteúdo inválido vira lista vazia");
    }

    #[test]
    fn link_rejects_column_the_parent_does_not_have() {
        let conn = seeded();
        conn.execute("INSERT INTO languages (id, name) VALUES (2, 'Inglês')", []).unwrap();
        assert!(matches!(
            link(&conn, "campuses", 1, "languages", 2),
            Err(AppError::InvalidColumn(_)) | Err(AppError::NotFound)
        ));
    }

    #[test]
    fn link_reports_missing_records() {
        let conn = seeded();
        assert!(matches!(link(&conn, "researchers", 999, "groups", 7), Err(AppError::NotFound)));
        assert!(matches!(link(&conn, "researchers", 1, "groups", 999), Err(AppError::NotFound)));
    }

    #[test]
    fn merge_keeps_primary_and_removes_the_others() {
        let mut conn = seeded();
        conn.execute("INSERT INTO research_groups (id, name) VALUES (9, 'Duplicado')", [])
            .unwrap();

        let mut resolved = Record::new();
        resolved.insert("name".into(), json!("Grupo Unificado"));

        let merged = merge(&mut conn, "groups", &[7, 8, 9], &resolved).unwrap();

        assert_eq!(merged["id"], json!(7));
        assert_eq!(merged["name"], json!("Grupo Unificado"));
        assert!(crud::get(&conn, "groups", 8).is_err());
        assert!(crud::get(&conn, "groups", 9).is_err());
    }

    /// The declared fix: a failure must not leave the primary updated and the
    /// duplicates half-deleted.
    #[test]
    fn merge_is_atomic() {
        let mut conn = seeded();
        let mut resolved = Record::new();
        resolved.insert("name".into(), json!("Nao deve persistir"));

        // An unknown route fails before the transaction opens; state untouched.
        assert!(merge(&mut conn, "inexistente", &[7, 8], &resolved).is_err());

        let g = crud::get(&conn, "groups", 7).unwrap();
        assert_eq!(g["name"], json!("Grupo A"));
        assert!(crud::get(&conn, "groups", 8).is_ok());
    }

    fn named(v: &str) -> Record {
        let mut r = Record::new();
        r.insert("name".into(), json!(v));
        r
    }

    fn titled(v: &str) -> Record {
        let mut r = Record::new();
        r.insert("title".into(), json!(v));
        r
    }

    fn col(conn: &Connection, table: &str, id: i64, column: &str) -> Option<String> {
        conn.query_row(&format!("SELECT {column} FROM {table} WHERE id = ?1"), [id], |r| r.get(0))
            .unwrap()
    }

    fn col_json(conn: &Connection, table: &str, id: i64, column: &str) -> Json {
        serde_json::from_str(&col(conn, table, id, column).expect("coluna nula")).unwrap()
    }

    fn exists(conn: &Connection, table: &str, id: i64) -> bool {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE id = ?1"), [id], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
            == 1
    }

    // ------------------------------------------------ FR-017 / B-09 (validação)

    #[test]
    fn merge_needs_at_least_two_sources() {
        let mut conn = seeded();
        assert!(matches!(merge(&mut conn, "groups", &[], &named("X")), Err(AppError::Validation(_))));
        assert!(matches!(merge(&mut conn, "groups", &[7], &named("X")), Err(AppError::Validation(_))));
        assert_eq!(crud::get(&conn, "groups", 7).unwrap()["name"], json!("Grupo A"));
    }

    /// B-09: `[7, 7]` apagava o próprio principal.
    #[test]
    fn merge_refuses_repeated_ids_and_keeps_everything() {
        let mut conn = seeded();
        for ids in [&[7, 7][..], &[7, 8, 7][..]] {
            assert!(matches!(merge(&mut conn, "groups", ids, &named("X")), Err(AppError::Validation(_))));
        }
        assert_eq!(crud::get(&conn, "groups", 7).unwrap()["name"], json!("Grupo A"));
        assert!(exists(&conn, "research_groups", 8));
    }

    // ------------------------------------------------------- FR-003/004/005 (B-04)

    /// B-04: em artigos (sem coluna `name`) o valor era descartado e os
    /// duplicados apagados mesmo assim.
    #[test]
    fn merge_applies_title_resolver_where_there_is_no_name() {
        let mut conn = seeded();
        conn.execute("INSERT INTO articles (id, title) VALUES (1, 'Artigo'), (2, 'Artigo (dup)')", [])
            .unwrap();
        let merged = merge(&mut conn, "articles", &[1, 2], &titled("Artigo Final")).unwrap();
        assert_eq!(merged["title"], json!("Artigo Final"));
        assert!(!exists(&conn, "articles", 2));
    }

    /// O cenário exato da perda de dados: payload sem o campo resolvido não pode
    /// apagar nada.
    #[test]
    fn merge_refuses_payload_without_the_resolver_value() {
        let mut conn = seeded();
        conn.execute("INSERT INTO articles (id, title) VALUES (1, 'A'), (2, 'B')", []).unwrap();
        for payload in [named("Ignorado"), titled("   "), Record::new()] {
            assert!(matches!(
                merge(&mut conn, "articles", &[1, 2], &payload),
                Err(AppError::Validation(_))
            ));
        }
        assert_eq!(col(&conn, "articles", 1, "title").as_deref(), Some("A"));
        assert!(exists(&conn, "articles", 2), "nada pode ser apagado");
    }

    #[test]
    fn merge_refuses_entity_without_name_or_title() {
        let mut conn = seeded();
        conn.execute("INSERT INTO proficiencies (id, reading) VALUES (1, 'a'), (2, 'b')", []).unwrap();
        assert!(matches!(
            merge(&mut conn, "proficiencies", &[1, 2], &named("X")),
            Err(AppError::Validation(_))
        ));
        assert!(exists(&conn, "proficiencies", 2));
    }

    // ------------------------------------------------------------- FR-004 (B-04b)

    /// Listas de vínculos dos duplicados somadas ao principal, sem repetir;
    /// vínculo único (campus) e campos comuns: o principal prevalece.
    #[test]
    fn merge_unions_link_lists_and_keeps_primary_single_values() {
        let mut conn = seeded();
        conn.execute_batch(
            r#"UPDATE researchers SET research_groups = '[{"id":7,"name":"Grupo A"}]',
                                      campus = '{"id":1,"name":"Vila Velha"}', resume = 'principal'
               WHERE id = 1;
               INSERT INTO researchers (id, name, research_groups, knowledge_areas, campus, resume) VALUES
                 (2, 'Ana Dup', '[{"id":7,"name":"Grupo A"},{"id":8,"name":"Grupo B"}]',
                  '[{"id":3,"name":"Educação"}]', '{"id":6,"name":"Serra"}', 'duplicado');"#,
        )
        .unwrap();

        merge(&mut conn, "researchers", &[1, 2], &named("Ana")).unwrap();

        let groups = col_json(&conn, "researchers", 1, "research_groups");
        let ids: Vec<i64> = groups.as_array().unwrap().iter().map(|g| g["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, vec![7, 8], "união sem repetir, principal primeiro");
        assert_eq!(col_json(&conn, "researchers", 1, "knowledge_areas")[0]["id"], json!(3));
        assert_eq!(col_json(&conn, "researchers", 1, "campus")["id"], json!(1));
        assert_eq!(col(&conn, "researchers", 1, "resume").as_deref(), Some("principal"));
    }

    /// Itens sem identificador (equipe de orientação) são unidos por igualdade.
    #[test]
    fn merge_unions_items_without_id_by_equality() {
        let mut conn = seeded();
        conn.execute_batch(
            r#"INSERT INTO advisorships (id, name, team) VALUES
                 (1, 'Orientação', '[{"name":"Karin","role":"Coordinator"}]'),
                 (2, 'Orientação dup', '[{"name":"Karin","role":"Coordinator"},{"name":"Daniel","role":"Researcher"}]');"#,
        )
        .unwrap();
        merge(&mut conn, "advisorships", &[1, 2], &named("Orientação")).unwrap();
        assert_eq!(col_json(&conn, "advisorships", 1, "team").as_array().unwrap().len(), 2);
    }

    // ------------------------------------------------------------ FR-016 (B-09)

    /// Listas em outras entidades: o vínculo ao absorvido vira vínculo ao
    /// principal (com o nome resolvido), sem duplicar quem já apontava para ele.
    #[test]
    fn merge_redirects_list_references_without_duplicates() {
        let mut conn = seeded();
        conn.execute_batch(
            r#"UPDATE researchers SET research_groups = '[{"id":8,"name":"Grupo B","campus":{"id":1,"name":"Vila Velha"}}]' WHERE id = 1;
               INSERT INTO researchers (id, name, research_groups) VALUES
                 (3, 'Bia', '[{"id":7,"name":"Grupo A"},{"id":8,"name":"Grupo B"}]');
               INSERT INTO students (id, name, research_groups) VALUES (4, 'Caio', '[{"id":8,"name":"Grupo B"}]');"#,
        )
        .unwrap();

        merge(&mut conn, "groups", &[7, 8], &named("Grupo Unificado")).unwrap();

        let r1 = col_json(&conn, "researchers", 1, "research_groups");
        assert_eq!(r1[0]["id"], json!(7), "id continua número, agora o principal");
        assert_eq!(r1[0]["name"], json!("Grupo Unificado"));
        assert_eq!(r1[0]["campus"]["id"], json!(1), "demais chaves do item preservadas");
        assert_eq!(col_json(&conn, "researchers", 3, "research_groups").as_array().unwrap().len(), 1);
        assert_eq!(col_json(&conn, "students", 4, "research_groups")[0]["id"], json!(7));
    }

    /// Vínculo único (objeto) e colunas de identificador escalares.
    #[test]
    fn merge_redirects_object_and_scalar_references() {
        let mut conn = seeded();
        conn.execute_batch(
            r#"INSERT INTO campuses (id, name) VALUES (1, 'Serra'), (2, 'Serra (dup)');
               INSERT INTO articles (id, title, campus) VALUES (5, 'Artigo', '{"id":2,"name":"Serra (dup)"}');
               UPDATE research_groups SET campus_id = '2', campus = '{"id":2,"name":"Serra (dup)"}' WHERE id = 7;"#,
        )
        .unwrap();

        merge(&mut conn, "campuses", &[1, 2], &named("Serra")).unwrap();

        assert_eq!(col_json(&conn, "articles", 5, "campus"), json!({"id": 1, "name": "Serra"}));
        assert_eq!(col(&conn, "research_groups", 7, "campus_id").as_deref(), Some("1"));
        assert_eq!(col_json(&conn, "research_groups", 7, "campus")["id"], json!(1));
    }

    /// Pessoas: `researcher_id`, membros/líderes de grupo e equipe de iniciativa
    /// (`person_id` + `person_name`), preservando as demais chaves.
    #[test]
    fn merge_redirects_person_references() {
        let mut conn = seeded();
        conn.execute_batch(
            r#"INSERT INTO researchers (id, name) VALUES (11, 'Ana S.');
               INSERT INTO awards (id, title, researcher_id) VALUES (1, 'Prêmio', '11');
               UPDATE research_groups SET members = '[{"id":11,"name":"Ana S.","role":"Leader"}]',
                                          leaders = '[{"id":11,"name":"Ana S.","role":"Leader"}]' WHERE id = 7;
               INSERT INTO initiatives (id, name, team) VALUES
                 (1, 'Projeto', '[{"person_id":11,"person_name":"Ana S.","roles":["Coordinator"]}]');"#,
        )
        .unwrap();

        merge(&mut conn, "researchers", &[1, 11], &named("Ana Souza")).unwrap();

        assert_eq!(col(&conn, "awards", 1, "researcher_id").as_deref(), Some("1"));
        let m = col_json(&conn, "research_groups", 7, "members");
        assert_eq!(m[0], json!({"id": 1, "name": "Ana Souza", "role": "Leader"}));
        assert_eq!(col_json(&conn, "research_groups", 7, "leaders")[0]["id"], json!(1));
        let t = col_json(&conn, "initiatives", 1, "team");
        assert_eq!(t[0], json!({"person_id": 1, "person_name": "Ana Souza", "roles": ["Coordinator"]}));
    }

    /// Autorreferência: filhos do absorvido passam ao principal; o principal não
    /// pode ficar apontando para si mesmo.
    #[test]
    fn merge_redirects_parent_ids_and_never_points_a_row_at_itself() {
        let mut conn = seeded();
        conn.execute_batch(
            "INSERT INTO initiatives (id, name, parent_id) VALUES
               (5, 'Programa', '6'), (6, 'Programa (dup)', NULL), (9, 'Projeto filho', '6');",
        )
        .unwrap();
        merge(&mut conn, "initiatives", &[5, 6], &named("Programa")).unwrap();
        assert_eq!(col(&conn, "initiatives", 9, "parent_id").as_deref(), Some("5"));
        assert_eq!(col(&conn, "initiatives", 5, "parent_id"), None);
    }

    /// SC-008 + isolamento: a fusão Horizon v2 redireciona só nas tabelas hv2_*.
    #[test]
    fn hv2_merge_redirects_only_hv2_references() {
        let mut conn = seeded();
        conn.execute_batch(
            r#"INSERT INTO hv2_research_groups (id, name) VALUES (7, 'A'), (8, 'B');
               INSERT INTO hv2_researchers (id, name, research_groups) VALUES (1, 'Ana', '[{"id":8,"name":"B"}]');
               UPDATE researchers SET research_groups = '[{"id":8,"name":"Grupo B"}]' WHERE id = 1;"#,
        )
        .unwrap();
        hv2_merge(&mut conn, "groups", &[7, 8], &named("AB")).unwrap();
        assert_eq!(col_json(&conn, "hv2_researchers", 1, "research_groups")[0]["id"], json!(7));
        assert_eq!(col_json(&conn, "researchers", 1, "research_groups")[0]["id"], json!(8), "Legacy intocado");
    }

    #[test]
    fn merge_tolerates_an_already_deleted_duplicate() {
        let mut conn = seeded();
        let mut resolved = Record::new();
        resolved.insert("name".into(), json!("Unificado"));
        // 4242 never existed; the merge should still complete.
        merge(&mut conn, "groups", &[7, 4242], &resolved).unwrap();
        assert_eq!(crud::get(&conn, "groups", 7).unwrap()["name"], json!("Unificado"));
    }

    /// SEP-039 T012: hv2_merge and hv2_link operate exclusively on `hv2_*` tables
    /// without touching the legacy tables.
    #[test]
    fn hv2_merge_and_link_operate_on_isolated_tables() {
        let mut conn = seeded();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name, research_groups) VALUES (1, 'Carlos V2', NULL)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO hv2_research_groups (id, name) VALUES (7, 'Grupo V2 A')", [])
            .unwrap();
        conn.execute("INSERT INTO hv2_research_groups (id, name) VALUES (8, 'Grupo V2 B')", [])
            .unwrap();

        // Link in hv2
        hv2_link(&conn, "researchers", 1, "groups", 7).unwrap();
        let r_v2 = crud::hv2_get(&conn, "researchers", 1).unwrap();
        let groups_v2: Vec<Json> = serde_json::from_str(r_v2["research_groups"].as_str().unwrap()).unwrap();
        assert_eq!(groups_v2.len(), 1);
        assert_eq!(groups_v2[0]["name"], "Grupo V2 A");

        // Legacy researcher 1 must still have NULL research_groups
        let r_legacy = crud::get(&conn, "researchers", 1).unwrap();
        assert!(r_legacy["research_groups"].is_null());

        // Merge in hv2
        let mut resolved = Record::new();
        resolved.insert("name".into(), json!("Grupo V2 Unificado"));
        let merged = hv2_merge(&mut conn, "groups", &[7, 8], &resolved).unwrap();
        assert_eq!(merged["name"], json!("Grupo V2 Unificado"));
        assert!(crud::hv2_get(&conn, "groups", 8).is_err());

        // Legacy group 8 must still exist untouched
        assert_eq!(crud::get(&conn, "groups", 8).unwrap()["name"], json!("Grupo B"));
    }
}
