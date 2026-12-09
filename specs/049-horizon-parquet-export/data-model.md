# Data Model: Exportação do Horizon em Parquet (`exports_parquet.zip` — Spec 038)

**Feature**: `049-horizon-parquet-export` (Issue #9)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

Nenhuma migração SQLite é necessária.

## 1. Mapeamento de Membros da Raiz (`exports_canonical.zip` → `exports_parquet.zip`)

Entradas em subdiretórios (contendo `/`, como `research_group_relationship_graphs/` e `project_sigpesq_files_json/`) são ignoradas.

| Tipo de `<stem>.json` na raiz | Saídas em `exports_parquet.zip` |
|-------------------------------|----------------------------------|
| Lista de objetos (inclusive `[]`) | `<stem>.parquet`, `<stem>.cols.json` |
| Grafo (`object.graph.nodes` + `object.graph.edges`) | `<stem>.nodes.parquet`, `<stem>.nodes.cols.json`, `<stem>.edges.parquet`, `<stem>.edges.cols.json`, `<stem>.meta.json` |
| Tabela embrulhada (`horizon_ids_canonical`→`ids`, `horizon_id_aliases_canonical`→`aliases`, `source_document_states_canonical`→`documents`) | `<stem>.parquet`, `<stem>.cols.json`, `<stem>.meta.json` |
| Qualquer outro arquivo na raiz (`export_manifest.json`, marts, `curation_report.json`, etc.) | `<stem>.json` (bytes idênticos) |

## 2. Tipagem de Colunas Parquet (Spec 038)

Colunas descobertas na ordem de primeira aparição das chaves nas linhas; chaves ausentes viram nulo.

| Valores não-nulos na coluna | Tipo Arrow / Parquet | Em `json_columns`? |
|-----------------------------|----------------------|--------------------|
| Algum valor `Array`/`Object` ou mais de um tipo escalar incompatível | `Utf8` (cada valor codificado via `serde_json::to_string`, UTF-8 sem escape ASCII) | **Sim** |
| Apenas inteiros | `Int64` (nullable) | Não |
| Apenas números com pelo menos um decimal | `Float64` (nullable) | Não |
| Apenas strings | `Utf8` (nullable) | Não |
| Apenas booleanos | `Boolean` (nullable) | Não |
| Todos nulos | `Null` (nullable) | Não |

## 3. Arquivos Auxiliares

- `<nome>.cols.json`: `{"json_columns": ["col_a", "col_b"]}` (na ordem das colunas da tabela).
- `<nome>.meta.json`:
  - Grafo: `{"metadata": ..., "graph_stats": ..., "graph": {"directed": ..., "multigraph": ..., "graph": ...}}`.
  - Tabela embrulhada: todas as chaves do objeto raiz exceto a chave das linhas (`ids` / `aliases` / `documents`).

## 4. `ExportSummary` (IPC)

```json
{
  "tables": [{ "table": "researchers", "rows": 120 }],
  "preserved_entries": 4,
  "path": "/dir/exports_canonical.zip",
  "parquet_path": "/dir/exports_parquet.zip"
}
```
