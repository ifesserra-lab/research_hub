//! Canonical archive export (SEP-019, adapted in SEP-032).
//!
//! SQLite holds everything as text; the canonical JSON carries booleans,
//! integers, floats, nulls and structure. The original archive is the only
//! record of which column was which, so every export reads the original's
//! `{table}_canonical.json` and casts column by column (research R2 — the
//! parquet schema no longer exists to be read).
//!
//! Mirrors the old `ParquetService.export_data` output shape, with two
//! declared differences (SEP-032): only `{table}_canonical.json` is emitted —
//! never parquet — and legacy `parquet/{table}_canonical.parquet` entries from
//! the original are dropped instead of preserved (R4). A failing table aborts
//! the export instead of being silently skipped.

use crate::error::AppError;
use crate::json_io::{self, ColType};
use crate::registry;
use rusqlite::Connection;
use serde_json::{Map, Number, Value as Json};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

pub const DEFAULT_FILENAME: &str = "portal_export_canonical.zip";

#[derive(serde::Serialize, Clone)]
pub struct TableExported {
    pub table: String,
    pub rows: usize,
}

#[derive(serde::Serialize)]
pub struct ExportSummary {
    pub tables: Vec<TableExported>,
    pub preserved_entries: usize,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parquet_path: Option<String>,
}

/// Write `canonical_bytes` to `target` and the companion `exports_parquet.zip`
/// (spec 038) to the same directory atomically (Issue #9 / FR-007):
/// builds the Parquet archive completely in memory before touching disk so a
/// conversion failure never writes a partial file.
pub fn write_dual_horizon_export(
    target: &std::path::Path,
    canonical_bytes: &[u8],
) -> Result<std::path::PathBuf, AppError> {
    let parquet_bytes = crate::parquet_export::build_parquet_archive(canonical_bytes)?;
    let parquet_target = target.with_file_name(crate::parquet_export::PARQUET_ARCHIVE_FILENAME);
    std::fs::write(target, canonical_bytes)?;
    std::fs::write(&parquet_target, &parquet_bytes)?;
    Ok(parquet_target)
}

/// Text back to boolean, accepting every spelling the Python map accepts.
fn as_bool(s: &str) -> Option<bool> {
    match s {
        "1" | "True" | "true" => Some(true),
        "0" | "False" | "false" => Some(false),
        _ => None,
    }
}

/// Build one JSON value from the stored text, casting to the type the original
/// file used.
///
/// Unparseable values become null rather than aborting — this is `to_numeric`
/// with `errors='coerce'`, kept for parity. Values without a known type leave
/// as text (FR-011).
fn json_cell(raw: Option<&str>, t: Option<ColType>) -> Json {
    let Some(s) = raw else { return Json::Null };
    match t {
        Some(ColType::Bool) => as_bool(s).map(Json::Bool).unwrap_or(Json::Null),
        Some(ColType::Int) => s
            .parse::<i64>()
            .ok()
            // "12.0" must reach 12: pandas writes floats for nullable integer
            // columns and astype() truncates.
            .or_else(|| s.parse::<f64>().ok().map(|f| f as i64))
            .map(|n| Json::Number(Number::from(n)))
            .unwrap_or(Json::Null),
        Some(ColType::Float) => s
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .and_then(Number::from_f64)
            .map(Json::Number)
            .unwrap_or(Json::Null),
        // Text and unknown types stay as text. Lists and objects (Structure)
        // become real structure so the exported JSON carries relationships
        // rather than escaped text.
        Some(ColType::Structure) => {
            serde_json::from_str(s).unwrap_or_else(|_| Json::String(s.to_string()))
        }
        _ => Json::String(s.to_string()),
    }
}

/// `json.dumps(..., ensure_ascii=False, indent=4)`.
fn to_pretty_json(records: &[Map<String, Json>]) -> Result<Vec<u8>, AppError> {
    let mut buf = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
    serde::Serialize::serialize(&records, &mut ser)
        .map_err(|e| AppError::Internal(format!("falha ao gerar JSON: {e}")))?;
    Ok(buf)
}

struct TableData {
    /// Column order taken from the original file when present (intersection
    /// with what the database manages), otherwise the registry's.
    order: Vec<String>,
    types: HashMap<String, ColType>,
    values: HashMap<String, Vec<Option<String>>>,
    rows: usize,
}

fn read_table(
    conn: &Connection,
    def: &registry::EntityDef,
    original: Option<(Vec<String>, HashMap<String, ColType>)>,
) -> Result<TableData, AppError> {
    let cols: Vec<&str> = def.columns.to_vec();
    let sql = format!("SELECT {} FROM {}", cols.join(", "), def.table);
    let mut stmt = conn.prepare(&sql)?;

    let mut values: HashMap<String, Vec<Option<String>>> =
        cols.iter().map(|c| ((*c).to_string(), Vec::new())).collect();
    let mut rows = 0usize;

    let mut q = stmt.query([])?;
    while let Some(row) = q.next()? {
        for (i, name) in cols.iter().enumerate() {
            // Everything is TEXT except id; read both as an optional string.
            let v: Option<String> = match row.get_ref(i)? {
                rusqlite::types::ValueRef::Null => None,
                rusqlite::types::ValueRef::Integer(n) => Some(n.to_string()),
                rusqlite::types::ValueRef::Real(f) => Some(f.to_string()),
                rusqlite::types::ValueRef::Text(t) => {
                    Some(String::from_utf8_lossy(t).into_owned())
                }
                rusqlite::types::ValueRef::Blob(_) => None,
            };
            values.get_mut(*name).unwrap().push(v);
        }
        rows += 1;
    }

    // Original column order, intersected with what we actually have — the exact
    // `[c for c in df_orig.columns if c in df.columns]` rule. Columns the
    // database has but the original does not are dropped, as they are today.
    let (order, types) = match original {
        Some((orig_order, orig_types)) => (
            orig_order.into_iter().filter(|c| values.contains_key(c)).collect(),
            orig_types,
        ),
        // No original archive: everything goes out as text, the degraded path.
        // Local-only `horizon_id` (SEP-044) is never emitted into `*_canonical.json`.
        None => (
            cols.iter()
                .filter(|&&c| c != "horizon_id")
                .map(|c| (*c).to_string())
                .collect(),
            HashMap::new(),
        ),
    };

    Ok(TableData { order, types, values, rows })
}

fn write_json(data: &TableData) -> Result<Vec<u8>, AppError> {
    let mut records = Vec::with_capacity(data.rows);
    for i in 0..data.rows {
        let mut rec = Map::with_capacity(data.order.len());
        for name in &data.order {
            rec.insert(name.clone(), json_cell(data.values[name][i].as_deref(), data.types.get(name).copied()));
        }
        records.push(rec);
    }
    to_pretty_json(&records)
}

fn build_archive_with_defs<F>(
    conn: &Connection,
    original: Option<&[u8]>,
    entities: &'static [registry::EntityDef],
    mut on_table: F,
) -> Result<(Vec<u8>, Vec<TableExported>, usize), AppError>
where
    F: FnMut(TableExported),
{
    let mut generated: HashMap<String, Vec<u8>> = HashMap::new();
    let mut exported = Vec::new();
    let exported_defs: Vec<&'static registry::EntityDef> =
        entities.iter().filter(|e| e.exported).collect();

    for def in &exported_defs {
        let canon = def.canonical_table();
        let json_path = format!("{canon}_canonical.json");

        // Column types of the original JSON file for this table, if present.
        // Research R2: the JSON itself is the schema source now.
        let original_schema = match original {
            Some(bytes) => {
                let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
                    .map_err(|e| AppError::Internal(format!("original.zip inválido: {e}")))?;
                // Read the bytes out before inspecting them: the entry borrows
                // the archive, and the borrow must end before `zip` is dropped.
                let target_entry = if zip.file_names().any(|n| n == json_path) {
                    Some(json_path.clone())
                } else {
                    zip.file_names()
                        .find(|n| n.ends_with(&format!("/{json_path}")))
                        .map(String::from)
                };

                let raw = match target_entry {
                    Some(ref name) => {
                        if let Ok(mut f) = zip.by_name(name) {
                            let mut buf = Vec::new();
                            f.read_to_end(&mut buf)?;
                            Some(buf)
                        } else {
                            None
                        }
                    }
                    None => None,
                };
                match raw {
                    Some(buf) => Some((
                        json_io::column_order(&buf)?,
                        json_io::infer_column_types(&buf)?,
                    )),
                    None => None,
                }
            }
            None => None,
        };

        // A failure here aborts the export instead of dropping the table
        // silently (FR-013).
        let data = read_table(conn, def, original_schema)
            .map_err(|e| AppError::Internal(format!("tabela {}: {e}", def.table)))?;

        generated.insert(json_path, write_json(&data)?);

        let done = TableExported { table: canon.to_string(), rows: data.rows };
        on_table(done.clone());
        exported.push(done);
    }

    // Legacy residue: parquet files of managed tables are neither regenerated
    // nor preserved (research R4) — the declared SEP-032 format change.
    let dropped: HashSet<String> = exported_defs
        .iter()
        .map(|def| format!("parquet/{}_canonical.parquet", def.canonical_table()))
        .collect();

    let mut out = Vec::new();
    let mut preserved = 0usize;
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut out));

        // Every entry the export does not replace — and did not drop — must
        // survive untouched: graphs, trackings, marts, nested archives. The
        // `raw_copy_file` path moves compressed bytes without recompressing.
        if let Some(bytes) = original {
            let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes))
                .map_err(|e| AppError::Internal(format!("original.zip inválido: {e}")))?;
            for i in 0..src.len() {
                let entry = src.by_index_raw(i).map_err(|e| AppError::Internal(e.to_string()))?;
                let name = entry.name().to_string();
                let base_name = name.rsplit('/').next().unwrap_or(&name);
                if generated.contains_key(&name)
                    || generated.contains_key(base_name)
                    || dropped.contains(&name)
                    || dropped.contains(base_name)
                {
                    continue;
                }
                writer
                    .raw_copy_file(entry)
                    .map_err(|e| AppError::Internal(format!("cópia de {name}: {e}")))?;
                preserved += 1;
            }
        }

        let opts: zip::write::FileOptions<()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        // Sorted so the archive is reproducible run to run.
        let mut names: Vec<&String> = generated.keys().collect();
        names.sort();
        for name in names {
            writer
                .start_file(name, opts)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            writer.write_all(&generated[name])?;
        }
        writer.finish().map_err(|e| AppError::Internal(e.to_string()))?;
    }

    Ok((out, exported, preserved))
}

/// Build the export archive.
///
/// `original` is the untouched archive kept by the import. When absent, the
/// export still runs but everything comes out as text — the degraded path the
/// Python version also had.
pub fn build_archive<F>(
    conn: &Connection,
    original: Option<&[u8]>,
    on_table: F,
) -> Result<(Vec<u8>, Vec<TableExported>, usize), AppError>
where
    F: FnMut(TableExported),
{
    build_archive_with_defs(conn, original, registry::ENTITIES, on_table)
}

/// Build the export archive for the isolated Horizon v2 tables (`hv2_*`),
/// emitting `{canonical_table}_canonical.json` and preserving all unmanaged
/// entries from `horizon_v2_original.zip` (SEP-039).
pub fn build_horizon_v2_archive<F>(
    conn: &Connection,
    original: Option<&[u8]>,
    on_table: F,
) -> Result<(Vec<u8>, Vec<TableExported>, usize), AppError>
where
    F: FnMut(TableExported),
{
    build_archive_with_defs(conn, original, registry::HORIZON_V2_ENTITIES, on_table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    /// A typed original in the new JSON-only format, plus unmanaged entries
    /// and one legacy parquet residue that must be dropped.
    fn typed_json_original() -> Vec<u8> {
        let researchers: &[u8] =
            br#"[{"id": 1, "name": "Original", "was_student": true, "classification_confidence": 0.5, "research_groups": [{"id": 3, "name": "GP"}]}]"#;
        let mut zip_bytes = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
            let opts: zip::write::FileOptions<()> = zip::write::FileOptions::default();
            z.start_file("researchers_canonical.json", opts).unwrap();
            z.write_all(researchers).unwrap();
            // Unmanaged entries that must survive untouched.
            z.start_file("mestrado/relatorio.html", opts).unwrap();
            z.write_all(b"<html>preservar</html>").unwrap();
            z.start_file("graphs/nodes.json", opts).unwrap();
            z.write_all(b"{\"n\":1}").unwrap();
            // Legacy residue of the old format: dropped, never preserved.
            z.start_file("parquet/researchers_canonical.parquet", opts).unwrap();
            z.write_all(b"residuo do formato antigo").unwrap();
            z.finish().unwrap();
        }
        zip_bytes
    }

    fn db_with_researcher() -> Connection {
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO researchers (id, name, was_student, classification_confidence, research_groups)
             VALUES (1, 'Editado', 'True', '0.75', '[{\"id\":3,\"name\":\"GP\"}]')",
            [],
        )
        .unwrap();
        conn
    }

    fn entry(zip_bytes: &[u8], name: &str) -> Vec<u8> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).unwrap();
        let mut f = z.by_name(name).unwrap();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        buf
    }

    /// T017 / FR-011: the original's JSON is the schema source. Text stored in
    /// the database comes back with the original types.
    #[test]
    fn restores_original_types_from_the_original_json() {
        let conn = db_with_researcher();
        let (out, _, _) = build_archive(&conn, Some(&typed_json_original()), |_| {}).unwrap();
        let json: Json = serde_json::from_slice(&entry(&out, "researchers_canonical.json")).unwrap();

        assert_eq!(json[0]["was_student"], Json::Bool(true), "bool voltou como texto");
        assert_eq!(json[0]["id"], 1, "inteiro voltou como texto");
        assert_eq!(json[0]["classification_confidence"], 0.75, "decimal voltou como texto");
        assert!(json[0]["name"].is_string());

        let groups = &json[0]["research_groups"];
        assert!(groups.is_array(), "vínculo deve ser estrutura real, não texto escapado");
        assert_eq!(groups[0]["id"], 3);
    }

    /// T016 / FR-009: the export emits only the 15 canonical JSONs.
    #[test]
    fn exports_only_canonical_json_files() {
        let conn = db::open_in_memory().unwrap();
        db::seed_admin(&conn).unwrap();
        let (out, tables, _) = build_archive(&conn, None, |_| {}).unwrap();

        assert_eq!(tables.len(), 15);
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&out)).unwrap();
        let names: Vec<String> =
            (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect();
        assert_eq!(names.len(), 15, "somente os 15 JSONs canônicos");
        assert!(names.iter().all(|n| n.ends_with("_canonical.json")));
        assert!(!names.iter().any(|n| n.starts_with("parquet/")), "parquet nunca sai");
        assert!(!names.iter().any(|n| n.contains("admins")));
    }

    /// T018 / R4: legacy managed parquet entries are dropped; unmanaged
    /// entries survive byte for byte.
    #[test]
    fn legacy_parquet_entries_are_dropped_not_preserved() {
        let conn = db_with_researcher();
        let original = typed_json_original();
        let (out, _, preserved) = build_archive(&conn, Some(&original), |_| {}).unwrap();

        assert_eq!(preserved, 2, "apenas html e json não gerenciados devem ser copiados");
        assert_eq!(entry(&out, "mestrado/relatorio.html"), b"<html>preservar</html>");
        assert_eq!(entry(&out, "graphs/nodes.json"), b"{\"n\":1}");
        assert!(
            zip::ZipArchive::new(std::io::Cursor::new(&out))
                .unwrap()
                .by_name("parquet/researchers_canonical.parquet")
                .is_err(),
            "o parquet legado da tabela gerenciada não pode reaparecer"
        );
    }

    #[test]
    fn json_is_indented_four_spaces_and_unescaped() {
        let conn = db::open_in_memory().unwrap();
        conn.execute("INSERT INTO campuses (id, name) VALUES (1, 'Ciências Agrárias')", [])
            .unwrap();

        let (out, _, _) = build_archive(&conn, None, |_| {}).unwrap();
        let json = String::from_utf8(entry(&out, "campuses_canonical.json")).unwrap();

        assert!(json.contains("\n        \"id\""), "indentação deve ser de 4 espaços");
        assert!(json.contains("Ciências Agrárias"), "UTF-8 não pode ser escapado");
        assert!(!json.contains("\\u00ea"));
    }

    #[test]
    fn null_is_emitted_as_json_null_not_nan() {
        let conn = db::open_in_memory().unwrap();
        conn.execute("INSERT INTO campuses (id, name) VALUES (1, NULL)", []).unwrap();

        let (out, _, _) = build_archive(&conn, None, |_| {}).unwrap();
        let text = String::from_utf8(entry(&out, "campuses_canonical.json")).unwrap();
        assert!(text.contains("\"name\": null"));
        assert!(!text.contains("NaN"));
    }

    /// The degraded path: no original archive means everything goes out as
    /// text — including booleans and relationship JSON (FR-011).
    #[test]
    fn works_without_an_original_archive() {
        let conn = db_with_researcher();
        let (out, _, preserved) = build_archive(&conn, None, |_| {}).unwrap();
        assert_eq!(preserved, 0);

        let json: Json = serde_json::from_slice(&entry(&out, "researchers_canonical.json")).unwrap();
        assert_eq!(json[0]["was_student"], Json::String("True".into()), "sem original, tudo é texto");
        assert_eq!(json[0]["id"], Json::String("1".into()));
        assert!(
            json[0]["research_groups"].is_string(),
            "vínculo sem tipo conhecido sai como texto"
        );
    }

    #[test]
    fn unparseable_numbers_become_null_not_errors() {
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO researchers (id, classification_confidence) VALUES (1, 'lixo')",
            [],
        )
        .unwrap();
        let (out, _, _) = build_archive(&conn, Some(&typed_json_original()), |_| {}).unwrap();
        let json: Json = serde_json::from_slice(&entry(&out, "researchers_canonical.json")).unwrap();
        assert!(json[0]["classification_confidence"].is_null(), "valor inválido vira null, como no to_numeric coerce");
    }

    #[test]
    fn boolean_accepts_every_spelling_the_python_map_accepts() {
        for (text, want) in [("1", true), ("True", true), ("true", true), ("0", false), ("False", false)] {
            assert_eq!(as_bool(text), Some(want), "não converteu {text}");
        }
        assert_eq!(as_bool("talvez"), None);
    }

    /// The criterion the whole feature exists for: import the real JSON-only
    /// archive, export it back, and check that nothing was lost or retyped.
    #[test]
    fn real_archive_round_trip_preserves_types_and_entries() {
        let archive_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent().unwrap().join("exports_canonical.zip");
        let original = std::fs::read(&archive_path).expect("fixture ausente");

        // Import into a scratch database, then export straight back out.
        let dir = std::env::temp_dir().join(format!(
            "rh-rt-{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut conn = db::open(&dir.join("hub.db")).unwrap();
        db::migrate(&conn).unwrap();
        crate::import::import_archive(&mut conn, &original, &dir, |_| {}).unwrap();

        let (out, tables, preserved) = build_archive(&conn, Some(&original), |_| {}).unwrap();

        // 698 original entries in the new exports_canonical.zip: 15 canonical JSONs
        // replaced by this export, the remaining 683 preserved byte-for-byte.
        assert_eq!(preserved, 683, "as entradas não gerenciadas devem sair intactas");
        assert_eq!(tables.len(), 15);

        let mut src = zip::ZipArchive::new(std::io::Cursor::new(&original)).unwrap();
        let mut dst = zip::ZipArchive::new(std::io::Cursor::new(&out)).unwrap();
        assert_eq!(dst.len(), 698, "o pacote exportado deve ter o mesmo total de entradas");
        assert!(
            (0..dst.len()).all(|i| !dst.by_index(i).unwrap().name().starts_with("parquet/")),
            "nenhum parquet pode existir no export"
        );

        // Unmanaged tracking and new pipeline files must survive byte for byte.
        for unmanaged_name in [
            "advisorships_tracking.json",
            "export_manifest.json",
            "horizon_ids_canonical.json",
            "horizon_id_aliases_canonical.json",
            "source_document_states_canonical.json",
            "initiatives_analytics_mart.json",
            "knowledge_areas_mart.json",
        ] {
            let mut before = Vec::new();
            src.by_name(unmanaged_name).unwrap().read_to_end(&mut before).unwrap();
            let mut after = Vec::new();
            dst.by_name(unmanaged_name).unwrap().read_to_end(&mut after).unwrap();
            assert_eq!(before, after, "entrada não gerenciada {unmanaged_name} foi alterada");
        }

        // Every canonical table must come back with the original's types.
        for def in registry::exported() {
            let path = format!("{}_canonical.json", def.table);

            let mut before = Vec::new();
            src.by_name(&path).unwrap().read_to_end(&mut before).unwrap();
            let mut after = Vec::new();
            dst.by_name(&path).unwrap().read_to_end(&mut after).unwrap();

            let t_before = json_io::infer_column_types(&before)
                .unwrap_or_else(|e| panic!("{}: original ilegível: {e}", def.table));
            let t_after = json_io::infer_column_types(&after)
                .unwrap_or_else(|e| panic!("{}: export ilegível: {e}", def.table));

            for (col, want) in &t_before {
                match t_after.get(col) {
                    Some(got) => assert_eq!(got, want, "{}#{col}: tipo não voltou ao original", def.table),
                    None => panic!("{}#{col}: coluna do original sumiu no export", def.table),
                }
            }
        }

        // And the campus data itself survived the round trip.
        let campuses: Json = serde_json::from_slice(&entry(&out, "campuses_canonical.json")).unwrap();
        assert_eq!(campuses.as_array().unwrap().len(), 23);
        assert_eq!(campuses[0]["name"], "Vila Velha");
        assert!(campuses[0]["campus"].is_null(), "nenhum campus aninhado pode voltar");

        // SEP-040: researchers and students must preserve the 22nd column `linkedin_url`
        let researchers: Json = serde_json::from_slice(&entry(&out, "researchers_canonical.json")).unwrap();
        assert_eq!(researchers.as_array().unwrap().len(), 18334);
        assert!(researchers[0].as_object().unwrap().contains_key("linkedin_url"));

        let students: Json = serde_json::from_slice(&entry(&out, "students_canonical.json")).unwrap();
        assert_eq!(students.as_array().unwrap().len(), 11717);
        assert!(students[0].as_object().unwrap().contains_key("linkedin_url"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_table_still_produces_valid_files() {
        let conn = db::open_in_memory().unwrap();
        let (out, tables, _) = build_archive(&conn, None, |_| {}).unwrap();
        assert!(tables.iter().all(|t| t.rows == 0));
        let json = String::from_utf8(entry(&out, "languages_canonical.json")).unwrap();
        assert_eq!(json.trim(), "[]");
    }

    /// SEP-039 T013: `build_horizon_v2_archive` reads from `hv2_*` tables, emits
    /// `{canonical_table}_canonical.json` (without the `hv2_` prefix), restores
    /// structured `initiatives.enrichment` objects when non-null (even when the
    /// first rows have `enrichment: null`), and preserves unmanaged entries.
    #[test]
    fn horizon_v2_round_trip_preserves_enrichment_and_entries() {
        let initiatives_orig: &[u8] = br#"[
            {"id": 1, "name": "Sem Enriquecimento", "enrichment": null},
            {"id": 2, "name": "Com SIGPesq", "enrichment": {"source": "sigpesq_project_files", "project_code": "6903", "needs_review": false, "palavras_chave": ["IA", "NLP"], "objetivos": {"geral": "Pesquisar IA", "especificos": ["E1"]}}}
        ]"#;
        let mut orig_zip = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut orig_zip));
            let opts: zip::write::FileOptions<()> = zip::write::FileOptions::default();
            for def in registry::horizon_v2_exported() {
                let name = format!("{}_canonical.json", def.canonical_table());
                z.start_file(name, opts).unwrap();
                if def.canonical_table() == "initiatives" {
                    z.write_all(initiatives_orig).unwrap();
                } else {
                    z.write_all(b"[]").unwrap();
                }
            }
            z.start_file("export_manifest.json", opts).unwrap();
            z.write_all(br#"{"key_fingerprint":"c833fb942765fd0c","official":true}"#).unwrap();
            z.start_file("horizon_ids_canonical.json", opts).unwrap();
            z.write_all(br#"{"rule_version":5,"ids":[]}"#).unwrap();
            z.finish().unwrap();
        }

        let dir = std::env::temp_dir().join(format!(
            "rh-hv2-rt-{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut conn = db::open(&dir.join("hub.db")).unwrap();
        db::migrate(&conn).unwrap();

        // Populate a legacy initiative to ensure `build_horizon_v2_archive` ignores legacy tables
        conn.execute("INSERT INTO initiatives (id, name) VALUES (99, 'Legado')", []).unwrap();

        crate::import::import_horizon_v2_archive(&mut conn, &orig_zip, &dir, |_| {}).unwrap();
        let (out, tables, preserved) = build_horizon_v2_archive(&conn, Some(&orig_zip), |_| {}).unwrap();

        assert_eq!(tables.len(), 15);
        assert_eq!(preserved, 2);

        let exported_initiatives: Json =
            serde_json::from_slice(&entry(&out, "initiatives_canonical.json")).unwrap();
        let arr = exported_initiatives.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert!(arr[0]["enrichment"].is_null());
        assert!(arr[1]["enrichment"].is_object(), "enrichment deve sair como objeto estruturado JSON");
        assert_eq!(arr[1]["enrichment"]["project_code"], "6903");
        assert_eq!(arr[1]["enrichment"]["objetivos"]["geral"], "Pesquisar IA");
        assert_eq!(
            entry(&out, "export_manifest.json"),
            br#"{"key_fingerprint":"c833fb942765fd0c","official":true}"#
        );
        assert_eq!(
            entry(&out, "horizon_ids_canonical.json"),
            br#"{"rule_version":5,"ids":[]}"#
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SEP-042 / SC-004: a tabela interna ai_chat_messages e tokens de IA
    /// jamais podem vazar para pacotes exportados.
    #[test]
    fn ai_chat_messages_e_gemini_token_sao_excluidos_das_exportacoes() {
        use crate::registry;

        // 1. Tabela interna não está no registry::exported()
        let exported_routes: Vec<&str> = registry::exported().map(|e| e.route).collect();
        assert_eq!(exported_routes.len(), 15);
        assert!(!exported_routes.contains(&"ai_chat_messages"));

        // 2. Não está em horizon_v2_exported()
        let hv2_exported: Vec<&str> = registry::horizon_v2_exported().map(|e| e.route).collect();
        assert_eq!(hv2_exported.len(), 15);
        assert!(!hv2_exported.contains(&"ai_chat_messages"));
    }
}

/// SEP-043 (T074, R14/SC-008): os ZIPs de exportação (e, por herança, o
/// upload ao GitHub, que usa os mesmos builders) ignoram as tabelas `lc_*`.
#[cfg(test)]
mod lc_exclusao {
    use super::*;
    use crate::db;
    use crate::listagens_cota::fixtures::{
        semear_sentinelas_lc, SENTINELA_LC_COTA, SENTINELA_LC_NOME,
    };

    fn entradas(zip_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).unwrap();
        let mut saida = Vec::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).unwrap();
            saida.push((f.name().to_string(), buf));
        }
        saida
    }

    fn contem(bytes: &[u8], agulha: &str) -> bool {
        bytes.windows(agulha.len()).any(|j| j == agulha.as_bytes())
    }

    fn com_dados_basicos() -> Connection {
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO researchers (id, name) VALUES (1, 'Pesquisador Teste')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO hv2_researchers (id, name) VALUES (1, 'Pesquisador V2 Teste')",
            [],
        )
        .unwrap();
        conn
    }

    #[test]
    fn zips_com_e_sem_listagens_sao_identicos() {
        let sem = com_dados_basicos();
        let com = com_dados_basicos();
        semear_sentinelas_lc(&com);

        let a = build_archive(&sem, None, |_| {}).unwrap().0;
        let b = build_archive(&com, None, |_| {}).unwrap().0;
        assert_eq!(a, b, "build_archive mudou com lc_* populadas");
        let a2 = build_horizon_v2_archive(&sem, None, |_| {}).unwrap().0;
        let b2 = build_horizon_v2_archive(&com, None, |_| {}).unwrap().0;
        assert_eq!(a2, b2, "build_horizon_v2_archive mudou com lc_* populadas");

        for zip_bytes in [&b, &b2] {
            for (nome, conteudo) in entradas(zip_bytes) {
                assert!(!nome.starts_with("lc_"), "arquivo lc_* no ZIP: {nome}");
                assert!(!contem(&conteudo, SENTINELA_LC_NOME), "{nome}");
                assert!(!contem(&conteudo, SENTINELA_LC_COTA), "{nome}");
                assert!(!contem(&conteudo, "MATSENTINELA"), "{nome}");
            }
            assert!(!contem(zip_bytes, SENTINELA_LC_NOME));
        }
    }

    /// SEP-044 T004: `build_horizon_v2_archive` nunca vaza a coluna local `horizon_id`
    /// para `*_canonical.json` (nem com original.zip nem no caminho degradado sem original).
    #[test]
    fn horizon_v2_export_never_leaks_horizon_id_column() {
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (1, 'Serra', 'campus:serra')",
            [],
        )
        .unwrap();

        // Caminho degradado (sem original.zip)
        let (zip_no_orig, _, _) = build_horizon_v2_archive(&conn, None, |_| {}).unwrap();
        let mut arc = zip::ZipArchive::new(std::io::Cursor::new(&zip_no_orig)).unwrap();
        let mut raw = String::new();
        arc.by_name("campuses_canonical.json").unwrap().read_to_string(&mut raw).unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(
            rows[0].as_object().unwrap().get("horizon_id").is_none(),
            "horizon_id vazou no export degradado: {raw}"
        );

        // Caminho com original.zip que não tinha horizon_id
        let mut orig_bytes = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut orig_bytes));
            let opts: zip::write::FileOptions<()> = zip::write::FileOptions::default();
            z.start_file("campuses_canonical.json", opts).unwrap();
            z.write_all(br#"[{"id": 1, "name": "Serra"}]"#).unwrap();
            z.finish().unwrap();
        }
        let (zip_with_orig, _, _) =
            build_horizon_v2_archive(&conn, Some(&orig_bytes), |_| {}).unwrap();
        let mut arc2 = zip::ZipArchive::new(std::io::Cursor::new(&zip_with_orig)).unwrap();
        let mut raw2 = String::new();
        arc2.by_name("campuses_canonical.json").unwrap().read_to_string(&mut raw2).unwrap();
        let rows2: Vec<serde_json::Value> = serde_json::from_str(&raw2).unwrap();
        assert!(
            rows2[0].as_object().unwrap().get("horizon_id").is_none(),
            "horizon_id vazou no export com original: {raw2}"
        );
    }

    #[test]
    fn write_dual_horizon_export_writes_sibling_exports_parquet_zip_and_fails_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO hv2_campuses (id, name, horizon_id) VALUES (1, 'Serra', 'campus:serra')",
            [],
        )
        .unwrap();

        let (canonical_bytes, _, _) = build_horizon_v2_archive(&conn, None, |_| {}).unwrap();
        let chosen = dir.path().join("custom_backup.zip");
        let parquet_path = write_dual_horizon_export(&chosen, &canonical_bytes).unwrap();

        assert_eq!(parquet_path, dir.path().join("exports_parquet.zip"));
        assert!(chosen.exists());
        assert!(parquet_path.exists());

        // Falha atômica: bytes inválidos não gravam nenhum dos dois arquivos
        let bad_dir = tempfile::tempdir().unwrap();
        let bad_target = bad_dir.path().join("exports_canonical.zip");
        assert!(write_dual_horizon_export(&bad_target, b"not a zip").is_err());
        assert!(!bad_target.exists());
        assert!(!bad_dir.path().join("exports_parquet.zip").exists());
    }
}
