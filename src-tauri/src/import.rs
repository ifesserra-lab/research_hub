//! Canonical archive ingestion (SEP-018, adapted in SEP-032).
//!
//! The primary source is `{table}_canonical.json` at the archive root; the
//! legacy `parquet/{table}_canonical.parquet` remains a fallback for old
//! packages, and the JSON wins when both exist (research R1).

use crate::error::AppError;
use crate::json_io;
use crate::parquet_io;
use crate::registry;
use rusqlite::Connection;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const ORIGINAL_ARCHIVE: &str = "original.zip";
pub const HORIZON_V2_ORIGINAL_ARCHIVE: &str = "horizon_v2_original.zip";

#[derive(serde::Serialize, Clone, Debug)]
pub struct TableLoaded {
    pub table: String,
    pub rows: usize,
}

#[derive(serde::Serialize, Debug)]
pub struct ImportSummary {
    pub tables: Vec<TableLoaded>,
    pub total_rows: usize,
    pub snapshot: Option<String>,
}

/// Copy the database aside before the import destroys it (FR-011).
///
/// The import wipes every curated row by design, and the Python version offers
/// no undo — hours of manual correction can be erased by one wrong file. Uses
/// SQLite's own backup API so a live WAL is captured consistently.
///
/// SEP-033: `prefix` distinguishes the domain creating the snapshot — the
/// Horizon import keeps `hub-`, the SRC import uses `src-` — so a snapshot
/// from one domain never reads as the other's (FR-015).
pub fn snapshot_with_prefix(
    conn: &Connection,
    data_dir: &Path,
    prefix: &str,
) -> Result<PathBuf, AppError> {
    let dir = data_dir.join("snapshots");
    std::fs::create_dir_all(&dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{prefix}-{stamp}.db"));

    let mut dest = Connection::open(&path)?;
    let backup = rusqlite::backup::Backup::new(conn, &mut dest)?;
    backup.run_to_completion(200, std::time::Duration::from_millis(0), None)?;
    drop(backup);

    // SEP-043 (R14): a API de backup copia o banco inteiro, inclusive as
    // listagens de matrícula (dados pessoais). Higieniza a CÓPIA: apagamento
    // seguro + VACUUM, sem WAL, para não sobrar nenhum byte no arquivo.
    dest.pragma_update(None, "journal_mode", "DELETE")?;
    dest.pragma_update(None, "secure_delete", "ON")?;
    for tabela in crate::registry::listagens_cota_tables() {
        dest.execute(&format!("DELETE FROM {tabela}"), [])?;
    }
    dest.execute_batch("VACUUM")?;
    Ok(path)
}

/// Horizon snapshot (kept name, same behavior as before SEP-033).
pub fn snapshot(conn: &Connection, data_dir: &Path) -> Result<PathBuf, AppError> {
    snapshot_with_prefix(conn, data_dir, "hub")
}

fn has_any_rows_for<'a>(
    conn: &Connection,
    entities: impl Iterator<Item = &'a registry::EntityDef>,
) -> Result<bool, AppError> {
    for def in entities {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {}", def.table), [], |r| r.get(0))?;
        if n > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn import_archive_with_defs<F>(
    conn: &mut Connection,
    archive_bytes: &[u8],
    data_dir: &Path,
    entities: &'static [registry::EntityDef],
    snapshot_prefix: &str,
    original_archive_name: &str,
    mut on_table: F,
) -> Result<ImportSummary, AppError>
where
    F: FnMut(TableLoaded),
{
    // Support nested zip archives (e.g. an outer wrapper zip containing exports_canonical.zip).
    let mut current_bytes = std::borrow::Cow::Borrowed(archive_bytes);
    for _ in 0..5 {
        let mut unwrapped = None;
        if let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(current_bytes.as_ref())) {
            let entries: Vec<String> = (0..z.len())
                .filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string()))
                .filter(|name| !name.ends_with('/'))
                .collect();

            let has_canonical = entries.iter().any(|e| {
                e.ends_with("_canonical.json") || e.ends_with("_canonical.parquet")
            });

            if !has_canonical {
                let zip_candidate = if entries.len() == 1 && entries[0].to_ascii_lowercase().ends_with(".zip") {
                    Some(entries[0].clone())
                } else if let Some(c) = entries.iter().find(|e| {
                    let lower = e.to_ascii_lowercase();
                    lower.ends_with(".zip") && lower.contains("canonical")
                }) {
                    Some(c.clone())
                } else {
                    entries.iter().find(|e| e.to_ascii_lowercase().ends_with(".zip")).cloned()
                };

                if let Some(inner_name) = zip_candidate {
                    if let Ok(mut inner_file) = z.by_name(&inner_name) {
                        let mut buf = Vec::new();
                        if inner_file.read_to_end(&mut buf).is_ok() {
                            unwrapped = Some(buf);
                        }
                    }
                }
            }
        }
        if let Some(bytes) = unwrapped {
            current_bytes = std::borrow::Cow::Owned(bytes);
        } else {
            break;
        }
    }

    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(current_bytes.as_ref()))
        .map_err(|e| AppError::Internal(format!("arquivo .zip inválido: {e}")))?;

    // Resolve the source of every managed table up front (research R1/R7).
    let names: Vec<String> = (0..zip.len())
        .filter_map(|i| zip.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();
    let has = |n: &str| names.iter().any(|name| name == n);

    enum Source {
        Json(String),
        Parquet(String),
    }

    let exported_defs: Vec<&'static registry::EntityDef> = entities.iter().filter(|e| e.exported).collect();

    let mut missing: Vec<&'static str> = Vec::new();
    let mut sources: Vec<(&'static registry::EntityDef, Source)> = Vec::new();
    for def in &exported_defs {
        let canon = def.canonical_table();
        let base = format!("{canon}_canonical");
        let json_path = format!("{base}.json");
        let parquet_path = format!("parquet/{base}.parquet");
        let parquet_file = format!("{base}.parquet");

        let matched = if has(&json_path) {
            Some(Source::Json(json_path))
        } else if has(&parquet_path) {
            Some(Source::Parquet(parquet_path))
        } else if let Some(p) = names.iter().find(|n| n.ends_with(&format!("/{json_path}"))) {
            Some(Source::Json(p.clone()))
        } else if let Some(p) = names.iter().find(|n| n.ends_with(&format!("/{parquet_file}"))) {
            Some(Source::Parquet(p.clone()))
        } else {
            None
        };

        if let Some(source) = matched {
            sources.push((*def, source));
        } else {
            missing.push(canon);
        }
    }
    if !missing.is_empty() {
        return Err(AppError::Validation(format!(
            "pacote sem o arquivo canônico das tabelas: {}",
            missing.join(", ")
        )));
    }

    // Snapshot only after the package proved complete, and always before rows
    // start disappearing (FR-011).
    let snapshot_path = if has_any_rows_for(conn, exported_defs.iter().copied())? {
        Some(snapshot_with_prefix(conn, data_dir, snapshot_prefix)?.display().to_string())
    } else {
        None
    };

    // One transaction for the whole import: a failure halfway leaves the
    // previous state intact rather than a half-loaded base (FR-009).
    let tx = conn.transaction()?;

    for def in &exported_defs {
        tx.execute(&format!("DELETE FROM {}", def.table), [])?;
    }

    let mut loaded = Vec::new();
    let mut total = 0usize;

    for (def, source) in sources {
        let entry = match &source {
            Source::Json(path) | Source::Parquet(path) => path,
        };
        let mut buf = Vec::new();
        zip.by_name(entry)
            .map_err(|e| AppError::Internal(format!("entrada ilegível {entry}: {e}")))?
            .read_to_end(&mut buf)?;

        let table = match &source {
            Source::Json(_) => json_io::read_columns(&buf, def.columns)?,
            Source::Parquet(_) => {
                let pq = parquet_io::read_columns(bytes::Bytes::from(buf), def.columns)?;
                // Both readers produce the same shape; unify on the JSON one.
                json_io::Table { columns: pq.columns, rows: pq.rows }
            }
        };
        if table.columns.is_empty() {
            continue;
        }

        let holes: Vec<String> = (1..=table.columns.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            def.table,
            table.columns.join(", "),
            holes.join(", ")
        );
        {
            let mut stmt = tx.prepare(&sql)?;
            for row in &table.rows {
                stmt.execute(rusqlite::params_from_iter(row.iter()))?;
            }
        }

        let entry_loaded = TableLoaded { table: def.canonical_table().to_string(), rows: table.len() };
        total += table.len();
        on_table(entry_loaded.clone());
        loaded.push(entry_loaded);
    }

    tx.commit()?;

    // Only after a successful commit is the archive kept for export (FR-010).
    std::fs::write(data_dir.join(original_archive_name), current_bytes.as_ref())?;

    Ok(ImportSummary { tables: loaded, total_rows: total, snapshot: snapshot_path })
}

/// Read the archive and load every canonical table it carries.
///
/// For each managed table the source is `{table}_canonical.json` at the root,
/// falling back to the legacy `parquet/{table}_canonical.parquet`; when both
/// exist the JSON wins (SEP-032, FR-006). A managed table with neither file
/// aborts the import before anything destructive happens (FR-014).
///
/// `on_table` is called as each table finishes, so the caller can emit progress
/// without this module knowing anything about Tauri.
pub fn import_archive<F>(
    conn: &mut Connection,
    archive_bytes: &[u8],
    data_dir: &Path,
    on_table: F,
) -> Result<ImportSummary, AppError>
where
    F: FnMut(TableLoaded),
{
    import_archive_with_defs(
        conn,
        archive_bytes,
        data_dir,
        registry::ENTITIES,
        "hub",
        ORIGINAL_ARCHIVE,
        on_table,
    )
}

/// Import the canonical archive into the isolated Horizon v2 tables (`hv2_*`),
/// keeping `horizon_v2_original.zip` and `horizon-v2-*` snapshots separate
/// from Horizon Legacy (SEP-039).
pub fn import_horizon_v2_archive<F>(
    conn: &mut Connection,
    archive_bytes: &[u8],
    data_dir: &Path,
    on_table: F,
) -> Result<ImportSummary, AppError>
where
    F: FnMut(TableLoaded),
{
    import_archive_with_defs(
        conn,
        archive_bytes,
        data_dir,
        registry::HORIZON_V2_ENTITIES,
        "horizon-v2",
        HORIZON_V2_ORIGINAL_ARCHIVE,
        on_table,
    )
}

pub fn looks_like_zip(path: &Path) -> bool {
    path.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::io::Write;

    /// Build a ZIP from raw name/bytes pairs (JSON fixtures and unmanaged entries).
    fn zip_from(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut zip_bytes = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
            let opts: zip::write::FileOptions<()> = zip::write::FileOptions::default();
            for (name, bytes) in entries {
                z.start_file(*name, opts).unwrap();
                z.write_all(bytes).unwrap();
            }
            z.finish().unwrap();
        }
        zip_bytes
    }

    /// A `{table}_canonical.json` body with id/name rows.
    fn campuses_json(rows: &[(i64, &str)]) -> Vec<u8> {
        let items: Vec<String> = rows
            .iter()
            .map(|(id, name)| format!(r#"{{"id": {id}, "name": "{name}"}}"#))
            .collect();
        format!("[{}]", items.join(", ")).into_bytes()
    }

    /// Build a minimal archive with one canonical parquet, written through
    /// arrow so the bytes are real parquet rather than a fixture.
    fn archive_with_campuses(rows: &[(i64, &str)]) -> Vec<u8> {
        use arrow::array::{Int64Array, StringArray};
        use arrow::datatypes::{DataType, Field, Schema};
        use arrow::record_batch::RecordBatch;
        use parquet::arrow::ArrowWriter;
        use std::sync::Arc;

        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, false),
            Field::new("name", DataType::Utf8, true),
        ]));
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(rows.iter().map(|(i, _)| *i).collect::<Vec<_>>())),
                Arc::new(StringArray::from(rows.iter().map(|(_, n)| *n).collect::<Vec<_>>())),
            ],
        )
        .unwrap();

        let mut parquet_bytes = Vec::new();
        {
            let mut w = ArrowWriter::try_new(&mut parquet_bytes, schema, None).unwrap();
            w.write(&batch).unwrap();
            w.close().unwrap();
        }

        // Complete package: the 14 tables this fixture does not exercise go as
        // empty JSON lists so the FR-014 completeness check passes.
        zip_from(&complete_package(vec![
            ("parquet/campuses_canonical.parquet", parquet_bytes),
            ("people_relationship_graph.nodes.json", b"[]".to_vec()),
        ]))
    }

    /// FR-014 requires every managed table's file to be present. Fixtures add
    /// the tables they do not exercise as empty JSON lists (empty tables load
    /// as nothing and emit no progress, so old expectations keep holding).
    fn complete_package(mut entries: Vec<(&'static str, Vec<u8>)>) -> Vec<(&'static str, Vec<u8>)> {
        /// Leak a tiny fixture name so it can sit in the entries vec as 'static.
        fn json_name(table: &str) -> &'static str {
            Box::leak(format!("{table}_canonical.json").into_boxed_str())
        }

        let missing: Vec<&'static str> = registry::exported()
            .filter(|def| {
                let json = format!("{}_canonical.json", def.table);
                let parquet = format!("parquet/{}_canonical.parquet", def.table);
                !entries.iter().any(|(n, _)| *n == json || *n == parquet)
            })
            .map(|def| def.table)
            .collect();
        for table in missing {
            entries.push((json_name(table), b"[]".to_vec()));
        }
        entries
    }

    fn fixture() -> (Connection, tempdir::Dir) {
        let dir = tempdir::Dir::new();
        let mut conn = db::open(&dir.path().join("hub.db")).unwrap();
        db::migrate(&conn).unwrap();
        db::seed_admin(&conn).unwrap();
        let _ = &mut conn;
        (conn, dir)
    }

    /// SC-001 (shape): declared rows land in the right table.
    #[test]
    fn loads_canonical_tables() {
        let (mut conn, dir) = fixture();
        let zip = archive_with_campuses(&[(1, "Serra"), (2, "Vitoria")]);

        let summary = import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();

        assert_eq!(summary.total_rows, 2);
        assert_eq!(summary.tables.len(), 1);
        assert_eq!(summary.tables[0].table, "campuses");

        let n: i64 = conn.query_row("SELECT COUNT(*) FROM campuses", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
    }

    /// Tests that nested zip archives (e.g. exports_canonical.zip inside an outer zip)
    /// are automatically unwrapped and imported.
    #[test]
    fn loads_nested_zip_archive() {
        let (mut conn, dir) = fixture();
        let inner_zip = archive_with_campuses(&[(1, "Serra"), (2, "Vitoria")]);
        let outer_zip = zip_from(&[("exports_canonical.zip", inner_zip)]);

        let summary = import_archive(&mut conn, &outer_zip, dir.path(), |_| {}).unwrap();

        assert_eq!(summary.total_rows, 2);
        assert_eq!(summary.tables.len(), 1);
        assert_eq!(summary.tables[0].table, "campuses");

        let n: i64 = conn.query_row("SELECT COUNT(*) FROM campuses", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);

        // Verify that the unwrapped inner archive is stored in data_dir
        let saved_bytes = std::fs::read(dir.path().join(ORIGINAL_ARCHIVE)).unwrap();
        let mut saved_zip = zip::ZipArchive::new(std::io::Cursor::new(saved_bytes)).unwrap();
        assert!(saved_zip.by_name("parquet/campuses_canonical.parquet").is_ok());
    }

    /// Tests that canonical files inside subdirectories (e.g. exports/campuses_canonical.json)
    /// are discovered and imported.
    #[test]
    fn loads_archive_with_subdirectory_prefix() {
        let (mut conn, dir) = fixture();
        let mut entries = Vec::new();
        for def in registry::exported() {
            let name: &'static str = Box::leak(format!("exports/{}_canonical.json", def.table).into_boxed_str());
            if def.table == "campuses" {
                entries.push((name, campuses_json(&[(1, "Serra")])));
            } else {
                entries.push((name, b"[]".to_vec()));
            }
        }
        let zip = zip_from(&entries);

        let summary = import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();
        assert_eq!(summary.total_rows, 1);
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM campuses", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    /// FR-007: relationship arrays reference these ids, so they must survive.
    #[test]
    fn preserves_explicit_ids() {
        let (mut conn, dir) = fixture();
        let zip = archive_with_campuses(&[(77, "Serra")]);
        import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();

        let name: String = conn
            .query_row("SELECT name FROM campuses WHERE id = 77", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Serra");
    }

    /// FR-008 / SC-005: the archive replaces the base rather than merging.
    #[test]
    fn replaces_previous_rows_and_is_repeatable() {
        let (mut conn, dir) = fixture();
        conn.execute("INSERT INTO campuses (name) VALUES ('Antigo')", []).unwrap();

        let zip = archive_with_campuses(&[(1, "Serra")]);
        import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();
        import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();

        let names: Vec<String> = conn
            .prepare("SELECT name FROM campuses")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(names, vec!["Serra"], "importar duas vezes não pode duplicar");
    }

    /// SC-002: wiping curated data must not log the admin out of their own app.
    #[test]
    fn admins_survive_the_import() {
        let (mut conn, dir) = fixture();
        let before: String = conn
            .query_row("SELECT hashed_password FROM admins", [], |r| r.get(0))
            .unwrap();

        import_archive(&mut conn, &archive_with_campuses(&[(1, "Serra")]), dir.path(), |_| {}).unwrap();

        let after: String = conn
            .query_row("SELECT hashed_password FROM admins", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, after);
    }

    /// SC-004 / FR-011: the only feature that can destroy user work must leave a way back.
    #[test]
    fn snapshots_before_wiping_existing_data() {
        let (mut conn, dir) = fixture();
        conn.execute("INSERT INTO campuses (name) VALUES ('Curado a mao')", []).unwrap();

        let summary =
            import_archive(&mut conn, &archive_with_campuses(&[(1, "Serra")]), dir.path(), |_| {}).unwrap();

        let snap = summary.snapshot.expect("deve haver snapshot quando havia dado");
        let restored = Connection::open(&snap).unwrap();
        let name: String = restored
            .query_row("SELECT name FROM campuses", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Curado a mao", "o snapshot deve conter o estado anterior");
    }

    #[test]
    fn no_snapshot_when_there_was_nothing_to_lose() {
        let (mut conn, dir) = fixture();
        let summary =
            import_archive(&mut conn, &archive_with_campuses(&[(1, "Serra")]), dir.path(), |_| {}).unwrap();
        assert!(summary.snapshot.is_none());
    }

    /// FR-010: the export step rebuilds the archive from this copy.
    #[test]
    fn keeps_an_untouched_copy_of_the_archive() {
        let (mut conn, dir) = fixture();
        let zip = archive_with_campuses(&[(1, "Serra")]);
        import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();

        let kept = std::fs::read(dir.path().join(ORIGINAL_ARCHIVE)).unwrap();
        assert_eq!(kept, zip, "a cópia deve ser byte a byte idêntica");
    }

    /// SC-003 / FR-009: a bad archive must not leave a half-loaded base.
    #[test]
    fn invalid_archive_leaves_database_untouched() {
        let (mut conn, dir) = fixture();
        conn.execute("INSERT INTO campuses (name) VALUES ('Intacto')", []).unwrap();

        let err = import_archive(&mut conn, b"isto nao e um zip", dir.path(), |_| {});
        assert!(err.is_err());

        let name: String = conn.query_row("SELECT name FROM campuses", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "Intacto");
    }

    /// FR-012: progress must be reported per table, not only at the end.
    #[test]
    fn reports_progress_per_table() {
        let (mut conn, dir) = fixture();
        let mut seen = Vec::new();
        import_archive(&mut conn, &archive_with_campuses(&[(1, "A"), (2, "B")]), dir.path(), |t| {
            seen.push((t.table, t.rows))
        })
        .unwrap();
        assert_eq!(seen, vec![("campuses".to_string(), 2)]);
    }

    #[test]
    fn rejects_non_zip_by_extension() {
        assert!(looks_like_zip(Path::new("/tmp/exports.zip")));
        assert!(looks_like_zip(Path::new("/tmp/exports.ZIP")));
        assert!(!looks_like_zip(Path::new("/tmp/exports.parquet")));
    }

    /// SC-001 (shape), SEP-032 T004: JSON-only archives land in the right table.
    #[test]
    fn loads_canonical_json_tables() {
        let (mut conn, dir) = fixture();
        let zip = zip_from(&complete_package(vec![
            ("campuses_canonical.json", campuses_json(&[(77, "Serra"), (2, "Vitoria")])),
            (
                "languages_canonical.json",
                br#"[{"id": 5, "name": "Portugues"}]"#.to_vec(),
            ),
            // Unmanaged entry, to prove it is skipped rather than parsed.
            ("people_relationship_graph.json", b"[]".to_vec()),
        ]));

        let mut seen = Vec::new();
        let summary = import_archive(&mut conn, &zip, dir.path(), |t| {
            seen.push((t.table, t.rows))
        })
        .unwrap();

        assert_eq!(summary.total_rows, 3);
        assert_eq!(summary.tables.len(), 2);
        assert_eq!(seen, vec![("campuses".to_string(), 2), ("languages".to_string(), 1)]);

        let name: String = conn
            .query_row("SELECT name FROM campuses WHERE id = 77", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Serra", "ids explícitos devem sobreviver");
    }

    /// FR-014 (T005, clarificação Q1): a package missing a managed table's
    /// file aborts with a clear error and leaves the base untouched.
    #[test]
    fn aborts_when_managed_table_file_missing() {
        let (mut conn, dir) = fixture();
        conn.execute("INSERT INTO campuses (name) VALUES ('Intacto')", []).unwrap();

        let zip = zip_from(&[("campuses_canonical.json", campuses_json(&[(1, "Serra")]))]);
        let err = import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap_err();

        assert!(
            err.to_string().contains("languages"),
            "o erro deve nomear a tabela faltante: {err}"
        );

        let name: String = conn.query_row("SELECT name FROM campuses", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "Intacto", "a base deve permanecer intacta");
        assert!(
            !dir.path().join("snapshots").exists(),
            "nenhum snapshot para uma importação que falhou na validação"
        );
        assert!(
            !dir.path().join(ORIGINAL_ARCHIVE).exists(),
            "o original não pode ser substituído por um pacote incompleto"
        );
    }

    /// FR-006 (T006): legacy packages keep working, and JSON wins when both
    /// formats carry the same table.
    #[test]
    fn legacy_packages_still_load_with_json_precedence() {
        let (mut conn, dir) = fixture();
        // Legacy pair: the parquet says "Antigo", the JSON says "Novo".
        let zip = zip_from(&complete_package(vec![
            ("parquet/campuses_canonical.parquet", {
                use arrow::array::{Int64Array, StringArray};
                use arrow::datatypes::{DataType, Field, Schema};
                use arrow::record_batch::RecordBatch;
                use parquet::arrow::ArrowWriter;
                use std::sync::Arc;
                let schema = Arc::new(Schema::new(vec![
                    Field::new("id", DataType::Int64, false),
                    Field::new("name", DataType::Utf8, true),
                ]));
                let batch = RecordBatch::try_new(
                    schema.clone(),
                    vec![
                        Arc::new(Int64Array::from(vec![1i64])),
                        Arc::new(StringArray::from(vec![Some("Antigo")])),
                    ],
                )
                .unwrap();
                let mut pq = Vec::new();
                {
                    let mut w = ArrowWriter::try_new(&mut pq, schema, None).unwrap();
                    w.write(&batch).unwrap();
                    w.close().unwrap();
                }
                pq
            }),
            ("campuses_canonical.json", campuses_json(&[(1, "Novo")])),
            // A table that only exists as JSON in this hypothetical package.
            ("languages_canonical.json", br#"[{"id": 5, "name": "Portugues"}]"#.to_vec()),
        ]));

        import_archive(&mut conn, &zip, dir.path(), |_| {}).unwrap();

        let name: String = conn.query_row("SELECT name FROM campuses", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "Novo", "quando JSON e parquet existem, o JSON vence");
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM languages", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1, "tabela apenas-JSON carrega mesmo em pacote com parquet");
    }

    /// SC-001 (counts), SEP-032 T007: the reference archive is now JSON-only;
    /// every managed table must load with the row count the file carries.
    #[test]
    fn reference_archive_matches_row_counts() {
        let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent().unwrap()
            .join("exports_canonical.zip");
        if !archive.exists() {
            panic!("fixture ausente: {}", archive.display());
        }

        let expected: &[(&str, i64)] = &[
            ("researchers", 18334), ("students", 11717), ("articles", 8079),
            ("initiatives", 15546), ("knowledge_areas", 1563),
            ("professional_activities", 9560), ("research_productions", 3732),
            ("research_groups", 353), ("proficiencies", 794), ("advisorships", 190),
            ("organizations", 440), ("awards", 183), ("campuses", 23),
            ("fellowships", 20), ("languages", 11),
        ];

        let (mut conn, dir) = fixture();
        let bytes = std::fs::read(&archive).unwrap();
        let summary = import_archive(&mut conn, &bytes, dir.path(), |_| {}).unwrap();

        for (table, want) in expected {
            let got: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(got, *want, "{table}: importado {got}, o arquivo tem {want}");
        }

        assert_eq!(summary.tables.len(), 15, "as 15 tabelas canonicas devem carregar");
        assert_eq!(summary.total_rows, expected.iter().map(|(_, n)| *n as usize).sum::<usize>());
    }

    /// SEP-039 T013: importing into `horizon_v2` loads `hv2_*` tables, saves
    /// `horizon_v2_original.zip`, creates `horizon-v2-*` snapshots when prior
    /// `hv2_*` data exists, and never touches the legacy Horizon tables or `original.zip`.
    #[test]
    fn horizon_v2_imports_isolated_from_legacy() {
        let (mut conn, dir) = fixture();
        conn.execute("INSERT INTO campuses (id, name) VALUES (1, 'Legado Intacto')", [])
            .unwrap();
        std::fs::write(dir.path().join(ORIGINAL_ARCHIVE), b"legacy-zip-bytes").unwrap();

        let zip1 = zip_from(&complete_package(vec![(
            "campuses_canonical.json",
            campuses_json(&[(10, "Serra V2"), (20, "Vitoria V2")]),
        )]));
        let summary1 = import_horizon_v2_archive(&mut conn, &zip1, dir.path(), |_| {}).unwrap();
        assert_eq!(summary1.total_rows, 2);
        assert!(summary1.snapshot.is_none(), "primeira importação hv2 não tinha dados hv2 prévios");
        assert!(dir.path().join(HORIZON_V2_ORIGINAL_ARCHIVE).exists());
        assert_eq!(
            std::fs::read(dir.path().join(ORIGINAL_ARCHIVE)).unwrap(),
            b"legacy-zip-bytes",
            "original.zip do Horizon Legacy não pode ser sobrescrito"
        );

        let hv2_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM hv2_campuses", [], |r| r.get(0))
            .unwrap();
        assert_eq!(hv2_count, 2);

        let legacy_name: String = conn
            .query_row("SELECT name FROM campuses WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(legacy_name, "Legado Intacto");

        // Second hv2 import must create a `horizon-v2-*` snapshot.
        let zip2 = zip_from(&complete_package(vec![(
            "campuses_canonical.json",
            campuses_json(&[(30, "Alegre V2")]),
        )]));
        let summary2 = import_horizon_v2_archive(&mut conn, &zip2, dir.path(), |_| {}).unwrap();
        let snap = summary2.snapshot.expect("segunda importação hv2 deve gerar snapshot");
        assert!(snap.contains("horizon-v2-"), "snapshot deve usar prefixo horizon-v2-: {snap}");
    }

    /// SC-001 (shape): declared rows land in the right table.

    /// Minimal scratch directory helper; avoids a dependency for four tests.
    mod tempdir {
        use std::path::{Path, PathBuf};
        pub struct Dir(PathBuf);
        impl Dir {
            pub fn new() -> Self {
                let n = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos();
                let p = std::env::temp_dir().join(format!("rh-test-{n}"));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}

/// SEP-043 (T077/T078, R14): nenhuma cópia (snapshot) carrega `lc_*`.
#[cfg(test)]
mod snapshot_lc {
    use super::*;
    use crate::db;

    const SENTINELA_NOME: &str = "SENTINELA_LC_NOME_SNAP_5H1";
    const SENTINELA_COTA: &str = "SENTINELA_LC_COTA_SNAP_8M3";

    fn semear(conn: &Connection) {
        conn.execute(
            "INSERT INTO lc_arquivos (nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, \
             linhas_rejeitadas, avisos_json, importado_em) VALUES ('listagem_2024_1.xlsx', 2024, 1, 1, 1, 0, '[]', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (1, 'P000001', ?1)",
            [SENTINELA_NOME],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, forma_ingresso, \
             cota, periodo_mais_recente) VALUES ('M1', 1, 'C', 'S', 'F', 'F', ?1, 4048)",
            [SENTINELA_COTA],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES ('M1', 4048)",
            [],
        )
        .unwrap();
        // dado de outro domínio: precisa sobreviver ao snapshot
        conn.execute(
            "INSERT INTO hv2_advisorships (name, advisorships) VALUES ('iniciativa', '[]')",
            [],
        )
        .unwrap();
    }

    fn contem(bytes: &[u8], agulha: &str) -> bool {
        bytes.windows(agulha.len()).any(|j| j == agulha.as_bytes())
    }

    #[test]
    fn snapshot_nao_carrega_dados_das_listagens() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::initialize(dir.path()).unwrap();
        semear(&conn);

        let path = snapshot_with_prefix(&conn, dir.path(), "hub").unwrap();

        // as 4 tabelas existem e estão vazias na cópia; o resto foi preservado
        let copia = Connection::open(&path).unwrap();
        for t in crate::registry::listagens_cota_tables() {
            let n: i64 = copia
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{t} não está vazia no snapshot");
        }
        let n: i64 = copia
            .query_row("SELECT COUNT(*) FROM hv2_advisorships", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        drop(copia);

        // nenhum byte-sentinela no arquivo inteiro (nem no WAL, se existir)
        let mut bytes = std::fs::read(&path).unwrap();
        let wal = std::path::PathBuf::from(format!("{}-wal", path.display()));
        if let Ok(b) = std::fs::read(&wal) {
            bytes.extend(b);
        }
        assert!(!contem(&bytes, SENTINELA_NOME), "nome vazou no snapshot");
        assert!(!contem(&bytes, SENTINELA_COTA), "cota vazou no snapshot");

        // o banco de origem permanece intacto
        for (t, esperado) in [("lc_arquivos", 1), ("lc_pessoas", 1), ("lc_matriculas", 1), ("lc_matricula_periodos", 1)] {
            let n: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, esperado, "origem alterada em {t}");
        }
    }
}
