# Implementation Plan: Correção de Falha na Importação com Tabelas de Listagens Ausentes (`no such table: lc_arquivos`)

**Branch**: `050-fix-missing-lc-tables` | **Date**: 2026-12-10 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/050-fix-missing-lc-tables/spec.md` (Issue #13)

## Summary

Eliminar o erro `"no such table: lc_arquivos"` na importação de `exports_canonical.zip` em bancos locais onde tabelas de listagens estão ausentes: tornar `snapshot_with_prefix` (`src-tauri/src/import.rs`) defensivo consultando `sqlite_master` antes de executar `DELETE FROM {tabela}` para cada tabela `lc_*` (preservando a limpeza LGPD quando existirem), e adicionar verificação/reparo idempotente (`verify_and_repair_schema`) em `db::migrate` (`src-tauri/src/db.rs`) para todas as migrações idempotentes de criação de tabelas (`003`, `004`, `007`, `008`, `009`, `011`) já cobertas pelo `user_version`, registrando aviso via `log::warn!` e recriando tabelas faltantes automaticamente ao abrir o aplicativo.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2)  
**Primary Dependencies**: `rusqlite = "0.32"`, `log = "0.4"`, `tauri = "2.11.3"` — **zero novas dependências e zero novas migrações SQLite**  
**Storage**: SQLite único (`hub.db`) + snapshots em `<app_data_dir>/snapshots/`  
**Testing**: `cargo test --manifest-path src-tauri/Cargo.toml`  
**Target Platform**: Desktop Linux, Windows e macOS (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Checagem via `sqlite_master` na abertura do banco e no snapshot em <1 ms  
**Constraints**: Nunca falhar snapshot por ausência de `lc_*`; nunca apagar dados existentes ao reparar schema; manter limpeza LGPD integral quando `lc_*` existirem  
**Scale/Scope**: Alterações pontuais em `src-tauri/src/import.rs` e `src-tauri/src/db.rs`

## Constitution Check

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes para snapshot sem `lc_*`, snapshot com `lc_*` populadas (LGPD) e `db::initialize` com tabelas ausentes escritos primeiro. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Fluxos normais de importação, listagens e snapshots permanecem intactos. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Testes unitários e de integração com SQLite em arquivo/memória via `cargo test`. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Reparo transparente na abertura do app sem scripts externos. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | Correção 100% autocontida no núcleo SQLite local. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Toda verificação e reparo reside em `src-tauri/src/import.rs` e `src-tauri/src/db.rs`. |

## Project Structure

### Documentation (this feature)

```text
specs/050-fix-missing-lc-tables/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── db-resilience.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/src/
├── import.rs                   # snapshot_with_prefix consultando sqlite_master antes de limpar lc_*
└── db.rs                       # verify_and_repair_schema em db::migrate para migrações idempotentes (003, 004, 007, 008, 009, 011)
```

## Complexity Tracking

Nenhuma violação da constituição a justificar.
