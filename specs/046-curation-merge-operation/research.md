# Research: Fusão de Duplicatas como Operação `merge` por `horizon_id`

**Feature**: `046-curation-merge-operation` (Issue #6 — Curadoria como fonte de verdade 3/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## R1. Reuso integral da tabela `hv2_curation_operations` (sem nova migração)

- **Decision**: Reutilizar diretamente a tabela `hv2_curation_operations` criada na migração `011_horizon_curation_operations.sql` (Issue #5), que já possui `CHECK (op IN ('set_field', 'merge'))`, `horizon_id` (armazenando `keep_horizon_id`) e `merged_horizon_ids_json TEXT` (armazenando o array JSON de `merged_horizon_ids`).
- **Rationale**: Elimina necessidade de nova migração SQLite, mantém todas as operações (`set_field` e `merge`) unificadas na mesma tabela, índices e tela de histórico (`/horizon/curadoria`), e facilita a serialização ordenada por `created_at` na Issue #7.
- **Alternatives considered**:
  - Criar uma tabela separada `hv2_merge_operations`: rejeitado porque fragmentaria a ordenação cronológica e duplicaria filtros/contadores de status.

## R2. Escopo de entidades aceitas para `merge` e validação pré-fusão

- **Decision**: Restringir `apply_merge_with_curation` em `src-tauri/src/curation_domain.rs` às entidades cujo `entity_type` pertence a `["person", "organization", "research_group"]` (rotas Horizon v2: `researchers`, `students`, `organizations`, `groups`), validando antes de executar a fusão local: `reason` não vazio, ≥ 2 IDs distintos, `horizon_id` não vazio no registro mantido e em todos os absorvidos, e `keep_horizon_id` ausente de `merged_horizon_ids`.
- **Rationale**: Atende diretamente à Clarificação Q2 e alinha 100% com o contrato da spec 046 do `horizon_etl` (Issue #7), impedindo que o curador acumule operações de fusão que seriam rejeitadas no envio.
- **Alternatives considered**:
  - Permitir fusão em todas as 15 entidades e validar apenas na Issue #7: rejeitado na Clarificação Q2.

## R3. Cancelamento de operação `merge` com status `pending`

- **Decision**: Estender `undo_pending_operation` em `src-tauri/src/curation_domain.rs` para também aceitar `op == "merge"` quando `status == "pending"`, removendo a linha de `hv2_curation_operations` sem tentar restaurar colunas locais (e mantendo bloqueio para `status != "pending"`). Na UI (`CurationOperationsPage.jsx`), a confirmação exibe aviso explícito de que os registros locais absorvidos só reaparecerão ao reimportar o ZIP.
- **Rationale**: Atende integralmente à Clarificação Q1 com risco zero de corrupção de vínculos cruzados entre tabelas locais.
- **Alternatives considered**:
  - Snapshot completo das linhas deletadas antes do merge: rejeitado na Clarificação Q1 por complexidade desproporcional.

## R4. Preservação intacta de `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json`

- **Decision**: `apply_merge_with_curation` executa apenas `special::hv2_merge` (sobre tabelas `hv2_*` no SQLite) e `INSERT INTO hv2_curation_operations`, sem jamais tocar em `horizon_v2_original.zip`, `horizon_ids_canonical.json` ou `horizon_id_aliases_canonical.json`.
- **Rationale**: Cumpre FR-005 e o contrato do `horizon_etl`, onde apenas o pipeline ETL cria aliases oficiais.
