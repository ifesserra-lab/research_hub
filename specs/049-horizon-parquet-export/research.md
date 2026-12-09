# Research: Exportação do Horizon em Parquet (`exports_parquet.zip` — Spec 038)

**Feature**: `049-horizon-parquet-export` (Issue #9)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## R1. Crates Parquet/Arrow já disponíveis (zero novas dependências)

- **Decision**: Reutilizar `parquet = "53"` (já configurado com features `["arrow", "zstd", ...]`), `arrow = "53"`, `zip = "2"` e `serde_json` (com `preserve_order`) já presentes em `src-tauri/Cargo.toml`.
- **Rationale**: Zero novas dependências, zero aumento no tempo de compilação e controle explícito sobre tipos Arrow, compressão `zstd` e serialização JSON `ensure_ascii=False`.
- **Alternatives considered**:
  - Adicionar `polars` ou chamar script Python externo: rejeitado (violaria arquitetura desktop sem Python e aumentaria drasticamente o binário).

## R2. Layout exato da Spec 038 do `horizon_etl` e determinismo byte a byte

- **Decision**: Criar o módulo puro `src-tauri/src/parquet_export.rs` com `build_parquet_archive(canonical_zip_bytes: &[u8]) -> Result<Vec<u8>, AppError>`:
  - Processa apenas arquivos na raiz do ZIP JSON (ignora diretórios e qualquer caminho contendo `/`, mantendo `research_group_relationship_graphs/` e `project_sigpesq_files_json/` somente no ZIP JSON).
  - Ordena os membros de entrada por nome lexicográfico crescente e grava todas as entradas do ZIP com timestamp fixo (`1980-01-01 00:00:00`) e `CompressionMethod::Deflated`, garantindo determinismo byte a byte.
  - Classifica cada `<stem>.json` da raiz na ordem:
    1. Tabela embrulhada (`horizon_ids_canonical` → `ids`, `horizon_id_aliases_canonical` → `aliases`, `source_document_states_canonical` → `documents`) → `<stem>.parquet`, `<stem>.cols.json`, `<stem>.meta.json`.
    2. Grafo (objeto com `graph.nodes` e `graph.edges`) → `<stem>.nodes.parquet`, `<stem>.nodes.cols.json`, `<stem>.edges.parquet`, `<stem>.edges.cols.json`, `<stem>.meta.json`.
    3. Tabela (lista de objetos, inclusive vazia `[]`) → `<stem>.parquet`, `<stem>.cols.json`.
    4. Pass-through (marts, `export_manifest.json`, resumos, `curation_report.json`) → `<stem>.json` com bytes originais idênticos.
  - Aplica compressão `zstd` (`Compression::ZSTD(ZstdLevel::default())`) em todos os `.parquet` e valida o teto de 100 MB (`100 * 1024 * 1024`) por arquivo interno e no ZIP final.
- **Rationale**: Alinhamento 100% fiel à spec 038 do `horizon_etl` e compatibilidade direta com `hyparquet` + `hyparquet-compressors` no `horizon_dashboard`.

## R3. Commit atômico duplo no GitHub (`upload_directory_with_branch`)

- **Decision**: Reutilizar `GitHubClient::upload_directory_with_branch` (já provado com `egressos` e `egressos_dados`) em uma nova função `upload_horizon_dual_export_with_options`, enviando `[canonical_filename, "exports_parquet.zip"]` no mesmo diretório pai de `cfg.path` em um único commit Git Data API (1 árvore, 1 commit, 1 atualização de ref).
- **Rationale**: Garante atomicidade real no GitHub: os dois pacotes nunca ficam de rodadas diferentes e qualquer falha na conversão Parquet aborta antes de qualquer chamada HTTP.

## R4. Convivência com `horizon_curations.json` (Q1) e nome fixo local (Q2)

- **Decision**:
  - Exportação local (`export_canonical_zip` e `export_horizon_v2_zip`): sempre gera `exports_parquet.zip` (nome fixo, Q2) no mesmo diretório do ZIP JSON escolhido.
  - Envio ao GitHub: `horizon` (upload direto de ZIP) envia `exports_canonical.zip` + `exports_parquet.zip` no mesmo commit; `horizon_v2` mantém o envio de curadoria `data/curation/horizon_curations.json` (Issue #7) intacto (Q1).
- **Rationale**: Resolve completamente a Issue #9 sem qualquer regressão nas Issues #4 a #8.
