# Quickstart: Validação de Resiliência a Tabelas `lc_*` Ausentes (Issue #13)

**Feature**: `050-fix-missing-lc-tables`  
**Date**: 2026-12-10  
**Contracts**: [db-resilience.md](./contracts/db-resilience.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Importação sem tabelas `lc_*` (`import.rs`):**
  - Banco em `user_version = 11` com `lc_arquivos`, `lc_pessoas`, `lc_matriculas` e `lc_matricula_periodos` removidas importa `exports_canonical.zip` (`import_archive` e `import_horizon_v2_archive`) sem erro, gerando o snapshot com sucesso.
  - Banco com tabelas `lc_*` populadas continua gerando snapshot com todas as tabelas `lc_*` vazias (LGPD).
- **Reparo automático na abertura do banco (`db.rs`):**
  - `db::initialize` em arquivo `hub.db` já em `user_version = 11` sem as 4 tabelas `lc_*` (e sem `hv2_curation_operations`) recria automaticamente todas as tabelas faltantes mantendo intactos os dados existentes em outras tabelas (ex.: `admins` / `campuses`).
  - Reabertura subsequente é idempotente e não altera nenhum registro.
