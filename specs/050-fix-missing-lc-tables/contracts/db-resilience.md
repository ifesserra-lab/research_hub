# Contract: Resiliência de Schema e Snapshot Pré-Importação

**Feature**: `050-fix-missing-lc-tables` (Issue #13)  
**Date**: 2026-12-10  
**Spec**: [spec.md](./spec.md)

## 1. `import::snapshot_with_prefix(conn, data_dir, prefix)`

- Cria a cópia de segurança em `snapshots/{prefix}-{stamp}.db` via `rusqlite::backup::Backup`.
- Antes de limpar cada tabela de `registry::listagens_cota_tables()`, consulta `sqlite_master` na conexão do snapshot (`dest`).
- Executa `DELETE FROM {tabela}` apenas nas tabelas presentes e finaliza com `VACUUM`.
- Nunca falha com `no such table: lc_*` caso qualquer tabela de listagens não exista no banco de origem.

## 2. `db::migrate(conn)` / `db::initialize(app_data_dir)`

- Aplica migrações pendentes (`current..MIGRATIONS.len()`), atualizando `PRAGMA user_version`.
- Executa `verify_and_repair_schema(conn, final_version)`:
  - Para cada migração idempotente (`3`, `4`, `7`, `8`, `9`, `11`) com `version <= final_version`, verifica existência das tabelas esperadas em `sqlite_master`.
  - Se houver ausência, registra `log::warn!` e reaplica a migração idempotente correspondente, preservando todos os dados já gravados em quaisquer outras tabelas.
