# Contract: Exportação Dupla Local e Envio Atômico `exports_canonical.zip` + `exports_parquet.zip`

**Feature**: `049-horizon-parquet-export` (Issue #9)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Conversor Puro (`parquet_export::build_parquet_archive`)

- **Entrada**: `canonical_zip_bytes: &[u8]`
- **Saída**: `Result<Vec<u8>, AppError>`
- **Garantias**:
  - Compressão `zstd` em todos os `.parquet`.
  - Limite máximo de `100 * 1024 * 1024` bytes por membro interno e para o arquivo `exports_parquet.zip` final.
  - Determinismo byte a byte em chamadas repetidas sobre o mesmo `canonical_zip_bytes`.
  - Falha atômica: qualquer erro de parsing, escrita Parquet ou limite excedido retorna `Err(AppError)` sem produzir pacote parcial.

## 2. Exportação Local (`export_canonical_zip` e `export_horizon_v2_zip`)

1. Gera `canonical_bytes` em memória.
2. Gera `parquet_bytes = parquet_export::build_parquet_archive(&canonical_bytes)?` em memória (se falhar, nada é gravado no disco).
3. Grava `target` (arquivo escolhido pelo usuário) e `target.with_file_name("exports_parquet.zip")` no mesmo diretório.
4. Retorna `ExportSummary` com `path` e `parquet_path`.

## 3. Envio ao GitHub (`sync_upload` para `project == "horizon"`)

1. Gera `canonical_bytes` e `parquet_bytes` em memória (falha atômica antes de qualquer chamada HTTP).
2. Calcula diretório pai `dir` e nome do arquivo JSON `canonical_name` a partir de `cfg.path` (ex.: `data/exports/exports_canonical.zip` → `dir = "data/exports"`, arquivos `["exports_canonical.zip", "exports_parquet.zip"]`).
3. Publica ambos via `upload_directory_with_branch` em **um único commit** na nova branch ou branch selecionada.
4. `project == "horizon_v2"` continua enviando exclusivamente `data/curation/horizon_curations.json` (Issue #7).
