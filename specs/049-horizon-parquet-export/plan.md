# Implementation Plan: Exportação do Horizon em Parquet (`exports_parquet.zip` — Spec 038)

**Branch**: `049-horizon-parquet-export` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/049-horizon-parquet-export/spec.md` (Issue #9)

## Summary

Implementar o conversor determinístico `src-tauri/src/parquet_export.rs` usando as crates `parquet = "53"` (`arrow` + `zstd`) e `zip = "2"` já presentes em `Cargo.toml` para transformar qualquer `exports_canonical.zip` recém-gerado em `exports_parquet.zip` no layout exato da spec 038 do `horizon_etl` (apenas membros da raiz, listas de objetos, grafos `nodes`/`edges`, tabelas embrulhadas `ids`/`aliases`/`documents`, pass-through de marts/manifestos, tipagem estrita + `json_columns` UTF-8, compressão `zstd`, teto de 100 MB e determinismo byte a byte). Integrar a geração dupla na exportação local (`export_canonical_zip` e `export_horizon_v2_zip` gravando `exports_parquet.zip` no mesmo diretório) e no envio direto de ZIP ao GitHub (`upload_horizon_dual_export_with_options` publicando ambos os pacotes no mesmo commit atômico), mantendo o fluxo de curadoria `horizon_curations.json` do `horizon_v2` 100% intocado.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `parquet = "53"` (`arrow`, `zstd`), `arrow = "53"`, `zip = "2"`, `serde_json = "1.0"` (`preserve_order`), `wiremock = "0.6"` (dev) — **zero novas dependências e zero novas migrações SQLite**  
**Storage**: Geração 100% em memória a partir dos bytes do `exports_canonical.zip` recém-exportado  
**Testing**: `cargo test` (unitários de round-trip Parquet + determinismo + `wiremock` offline) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Conversão de pacote típico Horizon em <1s em memória, mantendo teto de 100 MB por arquivo e pacote  
**Constraints**: Determinismo byte a byte, falha atômica (zero pacotes parciais), compatibilidade estrita com `hyparquet` + `zstd` e `horizon_etl` spec 038, `horizon_v2` GitHub upload (`horizon_curations.json`) intocado  
**Scale/Scope**: Novo módulo `src-tauri/src/parquet_export.rs` + integração em `lib.rs`, `export.rs`, `sync_github.rs`, `commands.rs` e `DataControlCenter.jsx`

## Constitution Check

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes unitários de layout spec 038, round-trip, determinismo, teto 100 MB e integração `wiremock` escritos primeiro. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | `horizon_v2` curadoria (`horizon_curations.json`), SRC, Egressos e Egressos — Dados permanecem 100% intocados. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Round-trip de leitura Parquet + `wiremock` offline + `Vitest`. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Exportação local e envio ao GitHub geram o pacote Parquet automaticamente sem passos extras. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | Zero Python, zero ferramentas externas; Parquet + `zstd` 100% nativos em Rust. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Toda a conversão spec 038, validação de limite e commit duplo vivem em `src-tauri/src/`. |

## Project Structure

### Documentation (this feature)

```text
specs/049-horizon-parquet-export/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── horizon-parquet-export.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/src/
├── parquet_export.rs           # Novo módulo: conversor spec 038 (canonical ZIP -> exports_parquet.zip zstd determinístico)
├── lib.rs                      # Exportação do módulo pub mod parquet_export
├── export.rs                   # ExportSummary.parquet_path opcional
├── sync_github.rs              # upload_horizon_dual_export_with_options (commit atômico canonical + parquet no mesmo diretório)
└── commands.rs                 # Exportação dupla local (export_canonical_zip & export_horizon_v2_zip) e upload duplo no sync_upload("horizon")

frontend/src/components/
└── DataControlCenter.jsx       # Exibição do caminho do exports_parquet.zip no resumo de exportação local
```

## Complexity Tracking

Nenhuma violação da constituição a justificar.
