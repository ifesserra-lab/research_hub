# Research: Correção de Falha na Importação com Tabelas de Listagens Ausentes (`no such table: lc_arquivos`)

**Feature**: `050-fix-missing-lc-tables` (Issue #13)  
**Date**: 2026-12-10  
**Spec**: [spec.md](./spec.md)

## R1. Limpeza defensiva em `snapshot_with_prefix` (`src-tauri/src/import.rs`)

- **Decision**: Antes de executar `DELETE FROM {tabela}` para cada tabela retornada por `registry::listagens_cota_tables()` dentro de `snapshot_with_prefix`, consultar `sqlite_master` (`SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1`) na conexão `dest` do snapshot. Só executar `DELETE FROM {tabela}` quando a tabela existir na cópia.
- **Rationale**: Impede que a ausência de `lc_arquivos`, `lc_pessoas`, `lc_matriculas` ou `lc_matricula_periodos` aborte a importação antes da leitura do ZIP, preservando integralmente a sanitização LGPD (`secure_delete = ON` + `DELETE` + `VACUUM`) sempre que qualquer tabela `lc_*` existir.
- **Alternatives considered**:
  - Ignorar qualquer erro de `dest.execute(...)`: rejeitado porque mascararia falhas reais de I/O, permissão ou corrupção durante a sanitização do snapshot.

## R2. Autoverificação e reparo idempotente na abertura do banco (`src-tauri/src/db.rs`)

- **Decision**: Adicionar `verify_and_repair_schema(conn, user_version)` ao final de `db::migrate(conn)` (acionada por `db::initialize` e `db::open_in_memory`). Para cada entrada de `IDEMPOTENT_TABLE_MIGRATIONS` cujo `version <= user_version` (migrações `003`, `004`, `007`, `008`, `009`, `011`, todas compostas exclusivamente por `CREATE TABLE IF NOT EXISTS` e `CREATE INDEX IF NOT EXISTS`), verificar via `sqlite_master` se todas as tabelas esperadas existem; se alguma faltar, registrar aviso com `log::warn!` e reaplicar `MIGRATIONS[version - 1]`.
- **Rationale**: Atende diretamente à Clarificação Q1 e FR-004/FR-005/FR-006 sem tocar em migrações não-idempotentes (`001`, `002`, `005` sem `IF NOT EXISTS`) nem em `ALTER TABLE` (`006`, `010`), preservando 100% dos dados existentes.
- **Alternatives considered**:
  - Verificar apenas a migração `009` (`lc_*`): rejeitado na Clarificação Q1 por não proteger outras tabelas idempotentes (`egressos_*`, `custom_dashboard_charts`, `ai_chat_messages`, `hv2_curation_operations`).

## R3. Diagnóstico da causa raiz

- **Finding**: Em um banco `hub.db` já marcado com `user_version = 11`, a ausência das tabelas `lc_*` decorre de artefatos legados ou externos (cópia/restauração de snapshot anterior à 009 onde `user_version` foi preservado/avançado fora do fluxo normal, ou uso de binário de outro branch sobre o mesmo arquivo SQLite). A combinação de limpeza defensiva no snapshot + autoverificação idempotente na abertura torna o sistema resiliente a qualquer uma dessas origens.

## R4. Escopo mínimo e zero novas dependências

- **Decision**: Nenhuma nova dependência em `Cargo.toml`, nenhuma nova migração SQLite (`MIGRATIONS.len()` permanece `11`) e nenhuma alteração no front-end.
