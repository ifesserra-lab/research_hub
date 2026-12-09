# Research: Leitura de `curation_report.json` e Reaplicação Local de Operações

**Feature**: `048-curation-report-reapply` (Issue #8 — Curadoria como fonte de verdade 5/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## R1. Parsing tolerante de `curation_report.json` na raiz do ZIP

- **Decision**: Ler `curation_report.json` da raiz de `exports_canonical.zip` dentro de `import_horizon_v2_archive` após o commit das 15 tabelas `hv2_*`. Aceitar as chaves de coleção `results`, `operations` ou um array JSON raiz, extraindo para cada item: `op_id`, `outcome`, `resolved_horizon_id` (opcional), `source_value` (opcional, string ou valor JSON convertido para string) e `reason` (opcional).
- **Rationale**: Desacopla o cliente de pequenas variações de envelope do `horizon_etl`, mantendo a importação resiliente quando o arquivo está ausente, vazio ou contém `op_id`s de outros curadores.
- **Alternatives considered**:
  - Exigir schema rígido e falhar a importação se `curation_report.json` faltar: rejeitado por FR-006 e retrocompatibilidade com ZIPs anteriores.

## R2. Propagação de alias (`resolved_horizon_id`) — Clarificação Q2

- **Decision**: Quando uma entrada do relatório casar uma operação local `sent` por `op_id` e informar `resolved_horizon_id` diferente do `old_horizon_id`, atualizar `horizon_id` na operação casada **e** propagar `old_horizon_id → resolved_horizon_id` para todas as outras operações locais com `status IN ('pending', 'sent')` que referenciem `old_horizon_id` (incluindo ocorrências dentro de `merged_horizon_ids_json`).
- **Rationale**: Evita que edições pendentes em um registro recém-absorvido no `horizon_etl` deixem de ser reaplicadas localmente por apontarem para o identificador antigo.

## R3. Reaplicação local de `pending`, `sent` e `conflict` — Clarificação Q1

- **Decision**: Ao final de `import_horizon_v2_archive`, iterar todas as operações locais com `status IN ('pending', 'sent', 'conflict')` em ordem `(created_at ASC, op_id ASC)`:
  - Para `set_field`: localizar o registro em `target_route` por `horizon_id`; em campos relacionais (`campus`, `research_group`, `organization`), resolver o `horizon_id` de destino na tabela recém-importada via `resolve_new_relational_value` preservando formato objeto/array da coluna local; atualizar a linha local diretamente sem criar nova operação.
  - Para `merge`: localizar o registro mantido (`keep_horizon_id`) e os registros absorvidos (`merged_horizon_ids`) que ainda existam na tabela recém-importada e invocar `special::hv2_merge(conn, &op.target_route, &source_ids, &keep_rec)` sem criar nova operação.
  - Se o `horizon_id` alvo (ou destino relacional) não existir no novo ZIP, ignorar com segurança e incrementar `reapply_skipped`.
- **Rationale**: Garante que 100% das correções ainda abertas (pendentes, em PR ou em conflito sob revisão) permaneçam visíveis ao curador após atualizar a base, de forma idempotente e sem nunca abortar a importação.

## R4. Zero novas migrações e zero novas dependências

- **Decision**: Reusar integralmente a tabela `hv2_curation_operations` da migração `011`, que já contém `report_outcome`, `report_reason`, `report_source_value` e o `CHECK` de `status` com todos os 8 valores (`pending`, `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`).
- **Rationale**: Mantém o schema estável e evita migração desnecessária.
