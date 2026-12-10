# Data Model: Correção de Falha na Importação com Tabelas de Listagens Ausentes

**Feature**: `050-fix-missing-lc-tables` (Issue #13)  
**Date**: 2026-12-10  
**Spec**: [spec.md](./spec.md)

Nenhuma nova migração SQLite é adicionada (`user_version` máximo permanece `11`).

## 1. Migrações Idempotentes Verificadas em `db::migrate`

| Versão (`user_version`) | Arquivo | Tabelas esperadas em `sqlite_master` |
|---|---|---|
| `3` | `003_egressos_tables.sql` | `egressos_files`, `egressos_rows` |
| `4` | `004_egressos_dados_tables.sql` | `egressos_dados_files`, `egressos_dados_rows` |
| `7` | `007_custom_dashboard_charts.sql` | `custom_dashboard_charts` |
| `8` | `008_ai_chat_messages.sql` | `ai_chat_messages` |
| `9` | `009_listagens_cota.sql` | `lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos` |
| `11` | `011_horizon_curation_operations.sql` | `hv2_curation_operations` |

- Regra de disparo: somente quando `current_user_version >= version` e ao menos uma tabela esperada daquela migração não existir em `sqlite_master` (`type = 'table'`).
- Ação: `log::warn!` identificando a versão e tabela(s) ausente(s) + `conn.execute_batch(MIGRATIONS[version - 1])` (100% `CREATE TABLE IF NOT EXISTS` / `CREATE INDEX IF NOT EXISTS`).

## 2. Higienização LGPD em `snapshot_with_prefix`

Para cada `tabela` em `registry::listagens_cota_tables()` (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`):
- Se existir em `sqlite_master` na cópia `dest`: executa `DELETE FROM {tabela}` antes de `VACUUM`.
- Se não existir em `sqlite_master` na cópia `dest`: ignora com segurança sem erro.
