# Contract: Reconciliação de `curation_report.json` e Reaplicação Local

**Feature**: `048-curation-report-reapply` (Issue #8 — Curadoria como fonte de verdade 5/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Fluxo de Importação (`import_horizon_v2_archive`)

Tanto na importação manual (`import_horizon_v2_zip`) quanto na sincronização via GitHub (`sync_download` com `project = "horizon_v2"`):

1. Carrega as 15 tabelas `hv2_*` e popula `horizon_id` via `horizon_ids_canonical.json`.
2. Extrai opcionalmente `curation_report.json` da raiz do ZIP.
3. Executa `curation_domain::reconcile_and_reapply_after_import(conn, report_bytes.as_deref())`:
   - Atualiza operações `sent` casadas por `op_id` com `status`, `report_outcome`, `report_source_value`, `report_reason` e `horizon_id` (propagando `resolved_horizon_id` para operações `pending`/`sent` com o mesmo `horizon_id` antigo).
   - Reaplica em ordem `(created_at ASC, op_id ASC)` todas as operações com `status IN ('pending', 'sent', 'conflict')` (`set_field` escalar/relacional e `merge`).
4. Retorna `ImportSummary` incluindo `curation_report: Some(CurationImportSummary)`.

## 2. Contrato de API (`GET /horizon-v2/curation/operations`)

`counts` passa a incluir:
```json
{
  "total": 6,
  "pending": 1,
  "sent": 1,
  "applied": 1,
  "already_matched": 1,
  "conflict": 1,
  "invalid": 1,
  "missing_record": 0,
  "superseded": 0
}
```

Cada item já retorna `report_outcome`, `report_reason` e `report_source_value` (quando presentes).

## 3. Contrato de Interface

- **`CurationOperationsPage.jsx`:**
  - Filtros de status incluem `Todas`, `Pendentes`, `Enviadas`, `Aplicadas`, `Já iguais` (`already_matched`), `Conflitos` (`conflict`), `Inválidas` (`invalid`), `Ausentes` (`missing_record`) e `Substituídas` (`superseded`).
  - Em operações `conflict` com `report_source_value`, exibe destaque: `Valor na fonte (ETL): <report_source_value>`.
  - Em operações `invalid` com `report_reason`, exibe destaque: `Motivo (ETL): <report_reason>`.
- **`DataControlCenter.jsx` e `SyncPanel.jsx`:**
  - Quando `summary.curation_report` trouxer atualizações do relatório ou operações reaplicadas (`updated > 0 || reapplied > 0`), exibe resumo conciso de reconciliação na mensagem de sucesso da importação.
