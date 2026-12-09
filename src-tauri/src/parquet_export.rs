//! Horizon Parquet archive generator (`exports_parquet.zip` — `horizon_etl` spec 038 / Issue #9).
//!
//! Converts a freshly exported `exports_canonical.zip` into a byte-for-byte
//! deterministic `exports_parquet.zip` using `zstd` compression, strict column
//! typing, `.cols.json` / `.meta.json` sidecars, root-only member filtering,
//! and atomic 100 MB size enforcement.

use crate::error::AppError;
use arrow::array::{ArrayRef, BooleanArray, Float64Array, Int64Array, NullArray, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use serde_json::{Map, Value as Json};
use std::collections::HashSet;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

/// Canonical Parquet archive filename expected by `horizon_dashboard` (`sync-etl-data.sh`).
pub const PARQUET_ARCHIVE_FILENAME: &str = "exports_parquet.zip";

/// GitHub and `horizon_dashboard` size limit (100 MB per member and for the archive itself).
pub const MAX_PARQUET_BYTES: usize = 100 * 1024 * 1024;

/// Wrapped table members defined by `horizon_etl` spec 038: `(json_stem, rows_key)`.
const WRAPPED_TABLES: &[(&str, &str)] = &[
    ("horizon_ids_canonical", "ids"),
    ("horizon_id_aliases_canonical", "aliases"),
    ("source_document_states_canonical", "documents"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColumnKind {
    Null,
    Bool,
    Int64,
    Float64,
    Utf8,
    JsonString,
}

fn infer_column_kind(rows: &[&Map<String, Json>], col: &str) -> ColumnKind {
    let mut has_nested = false;
    let mut has_bool = false;
    let mut has_int = false;
    let mut has_float = false;
    let mut has_str = false;

    for row in rows {
        let Some(val) = row.get(col) else { continue };
        match val {
            Json::Null => {}
            Json::Bool(_) => has_bool = true,
            Json::String(_) => has_str = true,
            Json::Number(n) => {
                if n.as_i64().is_some() {
                    has_int = true;
                } else {
                    has_float = true;
                }
            }
            Json::Array(_) | Json::Object(_) => {
                has_nested = true;
                break;
            }
        }
    }

    if has_nested {
        return ColumnKind::JsonString;
    }

    let has_num = has_int || has_float;
    let family_count = (has_bool as u8) + (has_str as u8) + (has_num as u8);
    if family_count > 1 {
        return ColumnKind::JsonString;
    }

    if has_bool {
        ColumnKind::Bool
    } else if has_str {
        ColumnKind::Utf8
    } else if has_float {
        ColumnKind::Float64
    } else if has_int {
        ColumnKind::Int64
    } else {
        ColumnKind::Null
    }
}

fn build_arrow_column(
    rows: &[&Map<String, Json>],
    col: &str,
    kind: ColumnKind,
) -> Result<(Field, ArrayRef), AppError> {
    match kind {
        ColumnKind::Null => {
            let field = Field::new(col, DataType::Null, true);
            let arr: ArrayRef = Arc::new(NullArray::new(rows.len()));
            Ok((field, arr))
        }
        ColumnKind::Bool => {
            let mut vals = Vec::with_capacity(rows.len());
            for row in rows {
                vals.push(row.get(col).and_then(|v| v.as_bool()));
            }
            let field = Field::new(col, DataType::Boolean, true);
            let arr: ArrayRef = Arc::new(BooleanArray::from(vals));
            Ok((field, arr))
        }
        ColumnKind::Int64 => {
            let mut vals = Vec::with_capacity(rows.len());
            for row in rows {
                vals.push(row.get(col).and_then(|v| v.as_i64()));
            }
            let field = Field::new(col, DataType::Int64, true);
            let arr: ArrayRef = Arc::new(Int64Array::from(vals));
            Ok((field, arr))
        }
        ColumnKind::Float64 => {
            let mut vals = Vec::with_capacity(rows.len());
            for row in rows {
                let f = row.get(col).and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_i64().map(|i| i as f64))
                });
                vals.push(f);
            }
            let field = Field::new(col, DataType::Float64, true);
            let arr: ArrayRef = Arc::new(Float64Array::from(vals));
            Ok((field, arr))
        }
        ColumnKind::Utf8 => {
            let mut vals: Vec<Option<&str>> = Vec::with_capacity(rows.len());
            for row in rows {
                vals.push(row.get(col).and_then(|v| v.as_str()));
            }
            let field = Field::new(col, DataType::Utf8, true);
            let arr: ArrayRef = Arc::new(StringArray::from(vals));
            Ok((field, arr))
        }
        ColumnKind::JsonString => {
            let mut vals: Vec<Option<String>> = Vec::with_capacity(rows.len());
            for row in rows {
                match row.get(col) {
                    None | Some(Json::Null) => vals.push(None),
                    Some(v) => {
                        // serde_json::to_string preserves UTF-8 without ASCII escaping (ensure_ascii=False).
                        let encoded = serde_json::to_string(v).map_err(|e| {
                            AppError::Internal(format!(
                                "falha ao serializar coluna JSON '{col}': {e}"
                            ))
                        })?;
                        vals.push(Some(encoded));
                    }
                }
            }
            let field = Field::new(col, DataType::Utf8, true);
            let arr: ArrayRef = Arc::new(StringArray::from(vals));
            Ok((field, arr))
        }
    }
}

/// Convert a slice of JSON row objects into `(parquet_bytes, cols_json_bytes)`.
fn rows_to_parquet_and_cols(rows: &[&Map<String, Json>]) -> Result<(Vec<u8>, Vec<u8>), AppError> {
    let mut col_order: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for row in rows {
        for key in row.keys() {
            if seen.insert(key.clone()) {
                col_order.push(key.clone());
            }
        }
    }

    let mut fields: Vec<Field> = Vec::with_capacity(col_order.len());
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(col_order.len());
    let mut json_columns: Vec<String> = Vec::new();

    for col in &col_order {
        let kind = infer_column_kind(rows, col);
        if kind == ColumnKind::JsonString {
            json_columns.push(col.clone());
        }
        let (field, arr) = build_arrow_column(rows, col, kind)?;
        fields.push(field);
        arrays.push(arr);
    }

    let schema = Arc::new(Schema::new(fields));
    let batch = if arrays.is_empty() {
        RecordBatch::new_empty(schema.clone())
    } else {
        RecordBatch::try_new(schema.clone(), arrays)
            .map_err(|e| AppError::Internal(format!("falha ao montar RecordBatch Arrow: {e}")))?
    };

    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .build();

    let mut parquet_buf: Vec<u8> = Vec::new();
    {
        let mut writer = ArrowWriter::try_new(&mut parquet_buf, schema, Some(props))
            .map_err(|e| AppError::Internal(format!("falha ao iniciar ArrowWriter Parquet: {e}")))?;
        writer
            .write(&batch)
            .map_err(|e| AppError::Internal(format!("falha ao gravar batch Parquet: {e}")))?;
        writer
            .close()
            .map_err(|e| AppError::Internal(format!("falha ao finalizar arquivo Parquet: {e}")))?;
    }

    let cols_json = serde_json::to_vec(&serde_json::json!({
        "json_columns": json_columns,
    }))
    .map_err(|e| AppError::Internal(format!("falha ao serializar .cols.json: {e}")))?;

    Ok((parquet_buf, cols_json))
}

fn as_object_rows(arr: &[Json]) -> Option<Vec<&Map<String, Json>>> {
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item.as_object()?;
        out.push(obj);
    }
    Some(out)
}

fn check_size(label: &str, bytes: &[u8], max_bytes: usize) -> Result<(), AppError> {
    if bytes.len() > max_bytes {
        return Err(AppError::TooLarge {
            limit_bytes: max_bytes,
        });
    }
    let _ = label;
    Ok(())
}

/// Convert `exports_canonical.zip` bytes into deterministic `exports_parquet.zip` bytes
/// following `horizon_etl` spec 038 with the default 100 MB limit.
pub fn build_parquet_archive(canonical_zip_bytes: &[u8]) -> Result<Vec<u8>, AppError> {
    build_parquet_archive_with_limit(canonical_zip_bytes, MAX_PARQUET_BYTES)
}

/// Same as [`build_parquet_archive`] with an injectable size ceiling for tests.
pub fn build_parquet_archive_with_limit(
    canonical_zip_bytes: &[u8],
    max_bytes: usize,
) -> Result<Vec<u8>, AppError> {
    let mut reader = zip::ZipArchive::new(Cursor::new(canonical_zip_bytes))
        .map_err(|e| AppError::Validation(format!("exports_canonical.zip inválido: {e}")))?;

    // Collect only root-level files (entries without '/'), sorted for determinism.
    let mut root_entries: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..reader.len() {
        let mut entry = reader
            .by_index(i)
            .map_err(|e| AppError::Validation(format!("falha ao ler entrada do ZIP: {e}")))?;
        let name = entry.name().to_string();
        if entry.is_dir() || name.contains('/') {
            continue;
        }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        root_entries.push((name, buf));
    }
    root_entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out_members: Vec<(String, Vec<u8>)> = Vec::new();

    for (name, raw_bytes) in root_entries {
        let Some(stem) = name.strip_suffix(".json") else {
            check_size(&name, &raw_bytes, max_bytes)?;
            out_members.push((name, raw_bytes));
            continue;
        };

        let parsed: Json = serde_json::from_slice(&raw_bytes).map_err(|e| {
            AppError::Validation(format!(
                "JSON inválido em '{name}' durante geração do pacote Parquet: {e}"
            ))
        })?;

        // 1) Wrapped table (horizon_ids_canonical, horizon_id_aliases_canonical, source_document_states_canonical)
        if let Some((_, rows_key)) = WRAPPED_TABLES.iter().find(|(s, _)| *s == stem) {
            if let Some(obj) = parsed.as_object() {
                if let Some(rows_arr) = obj.get(*rows_key).and_then(|v| v.as_array()) {
                    if let Some(rows) = as_object_rows(rows_arr) {
                        let (pq, cols) = rows_to_parquet_and_cols(&rows)?;
                        let mut meta = Map::new();
                        for (k, v) in obj {
                            if k != *rows_key {
                                meta.insert(k.clone(), v.clone());
                            }
                        }
                        let meta_bytes = serde_json::to_vec(&Json::Object(meta)).map_err(|e| {
                            AppError::Internal(format!("falha ao serializar {stem}.meta.json: {e}"))
                        })?;
                        out_members.push((format!("{stem}.parquet"), pq));
                        out_members.push((format!("{stem}.cols.json"), cols));
                        out_members.push((format!("{stem}.meta.json"), meta_bytes));
                        continue;
                    }
                }
            }
        }

        // 2) Graph (object with `graph` containing `nodes` and `edges` lists of objects)
        if let Some(obj) = parsed.as_object() {
            if let Some(gobj) = obj.get("graph").and_then(|v| v.as_object()) {
                if let (Some(nodes_arr), Some(edges_arr)) = (
                    gobj.get("nodes").and_then(|v| v.as_array()),
                    gobj.get("edges").and_then(|v| v.as_array()),
                ) {
                    if let (Some(nodes), Some(edges)) =
                        (as_object_rows(nodes_arr), as_object_rows(edges_arr))
                    {
                        let (nodes_pq, nodes_cols) = rows_to_parquet_and_cols(&nodes)?;
                        let (edges_pq, edges_cols) = rows_to_parquet_and_cols(&edges)?;

                        let mut meta = Map::new();
                        if let Some(md) = obj.get("metadata") {
                            meta.insert("metadata".to_string(), md.clone());
                        }
                        if let Some(gs) = obj.get("graph_stats") {
                            meta.insert("graph_stats".to_string(), gs.clone());
                        }
                        let mut graph_meta = Map::new();
                        for (k, v) in gobj {
                            if k != "nodes" && k != "edges" {
                                graph_meta.insert(k.clone(), v.clone());
                            }
                        }
                        meta.insert("graph".to_string(), Json::Object(graph_meta));
                        let meta_bytes = serde_json::to_vec(&Json::Object(meta)).map_err(|e| {
                            AppError::Internal(format!("falha ao serializar {stem}.meta.json: {e}"))
                        })?;

                        out_members.push((format!("{stem}.nodes.parquet"), nodes_pq));
                        out_members.push((format!("{stem}.nodes.cols.json"), nodes_cols));
                        out_members.push((format!("{stem}.edges.parquet"), edges_pq));
                        out_members.push((format!("{stem}.edges.cols.json"), edges_cols));
                        out_members.push((format!("{stem}.meta.json"), meta_bytes));
                        continue;
                    }
                }
            }
        }

        // 3) Regular table (list of objects, including empty list `[]`)
        if let Some(arr) = parsed.as_array() {
            if let Some(rows) = as_object_rows(arr) {
                let (pq, cols) = rows_to_parquet_and_cols(&rows)?;
                out_members.push((format!("{stem}.parquet"), pq));
                out_members.push((format!("{stem}.cols.json"), cols));
                continue;
            }
        }

        // 4) Passthrough (marts, export_manifest.json, summaries, curation_report.json, etc.)
        out_members.push((name, raw_bytes));
    }

    // Sort output members deterministically and enforce per-file 100 MB ceiling.
    out_members.sort_by(|a, b| a.0.cmp(&b.0));
    for (member_name, member_bytes) in &out_members {
        check_size(member_name, member_bytes, max_bytes)?;
    }

    // Write deterministic ZIP with fixed timestamp (1980-01-01 00:00:00).
    let fixed_dt = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0)
        .expect("fixed deterministic ZIP timestamp must be valid");
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(fixed_dt);

    let mut out_buf = Cursor::new(Vec::<u8>::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out_buf);
        for (member_name, member_bytes) in &out_members {
            writer
                .start_file(member_name, options)
                .map_err(|e| AppError::Internal(format!("falha ao criar entrada '{member_name}': {e}")))?;
            writer.write_all(member_bytes)?;
        }
        writer
            .finish()
            .map_err(|e| AppError::Internal(format!("falha ao finalizar exports_parquet.zip: {e}")))?;
    }

    let final_bytes = out_buf.into_inner();
    check_size(PARQUET_ARCHIVE_FILENAME, &final_bytes, max_bytes)?;
    Ok(final_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::Array;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
    use parquet::file::reader::{FileReader, SerializedFileReader};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (name, data) in entries {
                w.start_file(*name, opts).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    fn read_zip_entries(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
        let mut r = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut map = BTreeMap::new();
        for i in 0..r.len() {
            let mut f = r.by_index(i).unwrap();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            map.insert(f.name().to_string(), data);
        }
        map
    }

    /// Reference reader matching `horizon_etl`'s `read_member_back` for round-trip verification.
    fn read_parquet_back(pq_bytes: &[u8], cols_bytes: &[u8]) -> Vec<Map<String, Json>> {
        let cols_doc: Json = serde_json::from_slice(cols_bytes).unwrap();
        let json_cols: HashSet<String> = cols_doc["json_columns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();

        let raw = bytes::Bytes::copy_from_slice(pq_bytes);
        match SerializedFileReader::new(raw.clone()) {
            Ok(file_reader) => {
                if file_reader.metadata().file_metadata().num_rows() == 0 {
                    return Vec::new();
                }
            }
            Err(e) if e.to_string().contains("Repetition level must be defined") => {
                // Valid 0-column empty Parquet table (matches pyarrow.table({}));
                // verify PAR1 magic header and footer.
                assert!(pq_bytes.len() > 12);
                assert_eq!(&pq_bytes[..4], b"PAR1");
                assert_eq!(&pq_bytes[pq_bytes.len() - 4..], b"PAR1");
                return Vec::new();
            }
            Err(e) => panic!("unexpected parquet error: {e}"),
        }

        let builder = ParquetRecordBatchReaderBuilder::try_new(raw).unwrap();
        let reader = builder.build().unwrap();
        let mut rows = Vec::new();

        for batch_res in reader {
            let batch = batch_res.unwrap();
            let schema = batch.schema();
            for row_idx in 0..batch.num_rows() {
                let mut obj = Map::new();
                for (col_idx, field) in schema.fields().iter().enumerate() {
                    let col_name = field.name();
                    let col = batch.column(col_idx);
                    if col.is_null(row_idx) {
                        obj.insert(col_name.clone(), Json::Null);
                        continue;
                    }
                    let val = match field.data_type() {
                        DataType::Int64 => {
                            let a = col.as_any().downcast_ref::<Int64Array>().unwrap();
                            json!(a.value(row_idx))
                        }
                        DataType::Float64 => {
                            let a = col.as_any().downcast_ref::<Float64Array>().unwrap();
                            json!(a.value(row_idx))
                        }
                        DataType::Boolean => {
                            let a = col.as_any().downcast_ref::<BooleanArray>().unwrap();
                            json!(a.value(row_idx))
                        }
                        DataType::Utf8 => {
                            let a = col.as_any().downcast_ref::<StringArray>().unwrap();
                            let s = a.value(row_idx);
                            if json_cols.contains(col_name) {
                                serde_json::from_str::<Json>(s).unwrap()
                            } else {
                                Json::String(s.to_string())
                            }
                        }
                        DataType::Null => Json::Null,
                        other => panic!("unexpected Arrow type: {other:?}"),
                    };
                    obj.insert(col_name.clone(), val);
                }
                rows.push(obj);
            }
        }
        rows
    }

    #[test]
    fn spec_038_layout_handles_tables_empty_graphs_wrapped_passthrough_and_excludes_subdirs() {
        let researchers = json!([
            {
                "id": 1,
                "name": "José da Silva",
                "active": true,
                "score": 9.5,
                "mixed": 42,
                "campus": {"id": 1, "name": "Vitória"},
                "empty_col": null
            },
            {
                "id": 2,
                "name": "Maria",
                "active": false,
                "score": 8,
                "mixed": "texto",
                "campus": null
            }
        ]);
        let empty_table = json!([]);
        let graph = json!({
            "metadata": {"version": 1},
            "graph_stats": {"node_count": 1, "edge_count": 1},
            "graph": {
                "directed": false,
                "multigraph": false,
                "graph": {"name": "coauthorship"},
                "nodes": [{"id": "p1", "label": "Ada"}],
                "edges": [{"source": "p1", "target": "p1", "weight": 3}]
            }
        });
        let wrapped_ids = json!({
            "format_version": 1,
            "generated_at": "2026-12-09T00:00:00Z",
            "ids": [{"entity_type": "person", "id": 1, "horizon_id": "person:lattes:1"}]
        });
        let manifest_raw = br#"{"export_version": 1, "tables": ["researchers"]}"#;
        let curation_report_raw = br#"{"format_version": 1, "results": []}"#;

        let canonical_zip = make_zip(&[
            ("researchers_canonical.json", &serde_json::to_vec(&researchers).unwrap()),
            ("empty_canonical.json", &serde_json::to_vec(&empty_table).unwrap()),
            ("coauthorship_graph.json", &serde_json::to_vec(&graph).unwrap()),
            ("horizon_ids_canonical.json", &serde_json::to_vec(&wrapped_ids).unwrap()),
            ("export_manifest.json", manifest_raw),
            ("curation_report.json", curation_report_raw),
            ("research_group_relationship_graphs/g1.json", br#"{"skip": true}"#),
            ("project_sigpesq_files_json/p1.json", br#"{"skip": true}"#),
        ]);

        let pq_zip = build_parquet_archive(&canonical_zip).unwrap();
        let entries = read_zip_entries(&pq_zip);

        // Subdiretórios NUNCA entram no pacote Parquet
        assert!(!entries.keys().any(|k| k.contains('/')));

        // 1) Tabela normal
        assert!(entries.contains_key("researchers_canonical.parquet"));
        assert!(entries.contains_key("researchers_canonical.cols.json"));
        let cols: Json = serde_json::from_slice(&entries["researchers_canonical.cols.json"]).unwrap();
        assert_eq!(cols, json!({"json_columns": ["mixed", "campus"]}));

        // Round-trip exato + UTF-8 sem escape ASCII
        let back = read_parquet_back(
            &entries["researchers_canonical.parquet"],
            &entries["researchers_canonical.cols.json"],
        );
        assert_eq!(back.len(), 2);
        assert_eq!(back[0]["id"], json!(1));
        assert_eq!(back[0]["name"], json!("José da Silva"));
        assert_eq!(back[0]["active"], json!(true));
        assert_eq!(back[0]["score"], json!(9.5));
        assert_eq!(back[0]["mixed"], json!(42));
        assert_eq!(back[0]["campus"], json!({"id": 1, "name": "Vitória"}));
        assert_eq!(back[0]["empty_col"], Json::Null);
        assert_eq!(back[1]["score"], json!(8.0));
        assert_eq!(back[1]["mixed"], json!("texto"));

        // Verifica compressão ZSTD no Parquet gerado
        let pq_reader =
            SerializedFileReader::new(bytes::Bytes::copy_from_slice(&entries["researchers_canonical.parquet"]))
                .unwrap();
        let rg = pq_reader.metadata().row_group(0);
        for c in rg.columns() {
            assert_eq!(c.compression(), Compression::ZSTD(ZstdLevel::default()));
        }

        // 2) Tabela vazia
        assert!(entries.contains_key("empty_canonical.parquet"));
        assert_eq!(
            serde_json::from_slice::<Json>(&entries["empty_canonical.cols.json"]).unwrap(),
            json!({"json_columns": []})
        );
        let empty_back = read_parquet_back(
            &entries["empty_canonical.parquet"],
            &entries["empty_canonical.cols.json"],
        );
        assert!(empty_back.is_empty());

        // 3) Grafo
        assert!(entries.contains_key("coauthorship_graph.nodes.parquet"));
        assert!(entries.contains_key("coauthorship_graph.nodes.cols.json"));
        assert!(entries.contains_key("coauthorship_graph.edges.parquet"));
        assert!(entries.contains_key("coauthorship_graph.edges.cols.json"));
        let gmeta: Json = serde_json::from_slice(&entries["coauthorship_graph.meta.json"]).unwrap();
        assert_eq!(gmeta["metadata"], json!({"version": 1}));
        assert_eq!(gmeta["graph_stats"], json!({"node_count": 1, "edge_count": 1}));
        assert_eq!(gmeta["graph"]["directed"], json!(false));
        assert!(gmeta["graph"].get("nodes").is_none());

        // 4) Tabela embrulhada
        assert!(entries.contains_key("horizon_ids_canonical.parquet"));
        assert!(entries.contains_key("horizon_ids_canonical.cols.json"));
        let wmeta: Json = serde_json::from_slice(&entries["horizon_ids_canonical.meta.json"]).unwrap();
        assert_eq!(wmeta["format_version"], json!(1));
        assert!(wmeta.get("ids").is_none());
        let ids_back = read_parquet_back(
            &entries["horizon_ids_canonical.parquet"],
            &entries["horizon_ids_canonical.cols.json"],
        );
        assert_eq!(ids_back.len(), 1);
        assert_eq!(ids_back[0]["horizon_id"], json!("person:lattes:1"));

        // 5) Pass-through com bytes idênticos
        assert_eq!(entries["export_manifest.json"], manifest_raw);
        assert_eq!(entries["curation_report.json"], curation_report_raw);
    }

    #[test]
    fn parquet_archive_is_byte_deterministic_and_enforces_size_limit_and_atomic_errors() {
        let canonical_zip = make_zip(&[
            ("b_canonical.json", br#"[{"id": 1, "name": "B"}]"#),
            ("a_canonical.json", br#"[{"id": 2, "name": "A"}]"#),
        ]);

        let run1 = build_parquet_archive(&canonical_zip).unwrap();
        let run2 = build_parquet_archive(&canonical_zip).unwrap();
        assert_eq!(run1, run2, "duas conversões do mesmo ZIP devem ser idênticas byte a byte");

        // Limite de tamanho excedido -> TooLarge atômico
        let too_large = build_parquet_archive_with_limit(&canonical_zip, 64).unwrap_err();
        assert!(matches!(too_large, AppError::TooLarge { limit_bytes: 64 }));

        // JSON corrompido -> erro de validação atômico
        let bad_zip = make_zip(&[("broken_canonical.json", b"{not valid json")]);
        let bad_err = build_parquet_archive(&bad_zip).unwrap_err();
        assert!(matches!(bad_err, AppError::Validation(_)));
    }
}
