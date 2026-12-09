# Data Model: Leitura de `curation_report.json` e Reaplicação Local

**Feature**: `048-curation-report-reapply` (Issue #8 — Curadoria como fonte de verdade 5/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

Nenhuma nova migração SQLite é necessária. Reutiliza integralmente `hv2_curation_operations` (migração `011`).

## 1. Formato de Entrada (`curation_report.json` na raiz do ZIP)

```json
{
  "format_version": 1,
  "results": [
    {
      "op_id": "6f1c1234-5678-4abc-9def-0123456789ab",
      "outcome": "applied",
      "resolved_horizon_id": "person:lattes:0059221043399777"
    },
    {
      "op_id": "7a2b5678-1234-4def-8abc-9876543210fe",
      "outcome": "conflict",
      "source_value": "campus:colatina"
    },
    {
      "op_id": "8c3d9012-1234-4def-8abc-111122223333",
      "outcome": "invalid",
      "reason": "Campus de destino inexistente no catálogo"
    }
  ]
}
```

- Também aceita `"operations": [...]` ou array JSON raiz `[...]`.
- `outcome` aceitos: `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`.

## 2. Transições de Status em `hv2_curation_operations`

| Status anterior | Condição no `curation_report.json` | Novo status | Metadados gravados | Reaplicado localmente? |
|-----------------|------------------------------------|-------------|--------------------|------------------------|
| `pending` | (não enviado ainda) | `pending` | — | **Sim** |
| `sent` | Ausente do relatório | `sent` | — | **Sim** |
| `sent` | `outcome = "applied"` | `applied` | `report_outcome = "applied"` | Não |
| `sent` | `outcome = "already_matched"` | `already_matched` | `report_outcome = "already_matched"` | Não |
| `sent` | `outcome = "conflict"` | `conflict` | `report_outcome = "conflict"`, `report_source_value` | **Sim** (mantém correção ativa — Q1) |
| `sent` | `outcome = "invalid"` | `invalid` | `report_outcome = "invalid"`, `report_reason` | Não |
| `sent` | `outcome = "missing_record"` | `missing_record` | `report_outcome = "missing_record"` | Não |
| `sent` | `outcome = "superseded"` | `superseded` | `report_outcome = "superseded"` | Não |

- Se `resolved_horizon_id` for informado e diferente do `horizon_id` atual da operação casada: atualiza `horizon_id` na operação casada e propaga o alias para demais operações `pending`/`sent` que ainda referenciem o `horizon_id` antigo (Q2).

## 3. Resumo de Reconciliação (`CurationImportSummary`)

Anexado opcionalmente ao `ImportSummary` como `curation_report` (presente apenas na importação `horizon_v2`):

```json
{
  "report_present": true,
  "updated": 4,
  "applied": 1,
  "already_matched": 1,
  "conflict": 1,
  "invalid": 1,
  "missing_record": 0,
  "superseded": 0,
  "aliases_resolved": 1,
  "reapplied": 2,
  "reapply_skipped": 0
}
```

## 4. Contadores de Status (`CurationStatusCounts`)

Expandido com os novos contadores (todos iniciando em `0`):
- `total`, `pending`, `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`.
