# Quickstart: Validação da Exportação Parquet (`exports_parquet.zip` — Issue #9)

**Feature**: `049-horizon-parquet-export`  
**Date**: 2026-12-09  
**Contracts**: [horizon-parquet-export.md](./contracts/horizon-parquet-export.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Layout Spec 038 (`parquet_export.rs`)**:
  - Lista de objetos (normal e vazia `[]`) → `<nome>.parquet` (`zstd`) + `<nome>.cols.json`.
  - Grafo (`graph.nodes` + `graph.edges`) → `.nodes.parquet`, `.nodes.cols.json`, `.edges.parquet`, `.edges.cols.json`, `.meta.json`.
  - Tabelas embrulhadas (`horizon_ids_canonical` / `horizon_id_aliases_canonical` / `source_document_states_canonical`) → `.parquet`, `.cols.json`, `.meta.json`.
  - Pass-through (`export_manifest.json`, marts, `curation_report.json`) → bytes idênticos; subdiretórios (`research_group_relationship_graphs/`, `project_sigpesq_files_json/`) excluídos.
  - Tipagem estrita (`int64`, `float64`, `utf8`, `bool`, `null`, e `json_columns` UTF-8 sem escape ASCII) com round-trip exato lendo o Parquet de volta.
  - Determinismo byte a byte (duas conversões geram exatamente os mesmos bytes).
  - Limite de 100 MB validado e falha atômica em JSON corrompido.
- **Envio atômico no GitHub (`tests/sync_github.rs` com `wiremock`)**:
  - Upload `horizon` publica `exports_canonical.zip` e `exports_parquet.zip` no mesmo diretório e no mesmo commit (1 árvore com 2 blobs).
  - Upload `horizon_v2` continua enviando apenas `data/curation/horizon_curations.json`.

## 2. Validação do Front-end (`Vitest` + Build)

```bash
npm --prefix frontend test && npm --prefix frontend run build
```

Cenários cobertos:
- `DataControlCenter.jsx` exibe o caminho do `exports_parquet.zip` gerado junto ao `exports_canonical.zip` após exportação local.
