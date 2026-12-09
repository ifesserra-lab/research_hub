# Contract: Fusão com Operação `merge`, Cancelamento `pending` e Exibição no Histórico

**Feature**: `046-curation-merge-operation` (Issue #6 — Curadoria como fonte de verdade 3/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Fusão Horizon v2 (`POST /horizon-v2/merge/:entity` → `hv2_merge_entities`)

### Entrada

```json
{
  "source_ids": [10, 20],
  "resolved_data": { "name": "Prof. Ada Lovelace" },
  "reason": "Mesmo pesquisador com cadastro duplicado no SigPesq"
}
```

- `frontend/src/services/api.js` encaminha `reason` (quando presente) para `hv2_merge_entities(entity, sourceIds, resolvedData, reason)`.
- O backend lê `author` de `state.require_session()?.username`.

### Comportamento & Erros

- Entidade fora de `person`/`organization`/`research_group`, `reason` vazio, ou qualquer registro envolvido sem `horizon_id` → retorna erro `validation` sem alterar `hv2_*`.
- Em sucesso: aplica a fusão local, grava a operação `merge` (`status = 'pending'`) em `hv2_curation_operations`, e retorna o `Record` resultante.

## 2. Listagem e Cancelamento (`GET/DELETE /horizon-v2/curation/operations`)

- `GET /horizon-v2/curation/operations` retorna tanto `set_field` quanto `merge`; itens `merge` trazem `keep_horizon_id` e `merged_horizon_ids: string[]`.
- `DELETE /horizon-v2/curation/operations/:opId` remove a operação `merge` quando `status === "pending"` (retornando `validation` se `status !== "pending"`).

## 3. Contrato de Interface

- **`MergeModal.jsx` (quando `requireReason = true`, na aba Horizon v2):**
  - Exibe campo obrigatório **"Motivo da fusão"** (`reason`) além do nome/título final.
  - Botão **Confirmar Fusão** só é habilitado quando nome/título e motivo estão preenchidos.
- **`CurationOperationsPage.jsx` (`/horizon/curadoria`):**
  - Para `op === 'merge'`: exibe badge `merge`, `Mantido: <keep_horizon_id>` e lista `Absorvidos: <merged_horizon_ids>`.
  - Para `op === 'merge' && status === 'pending'`: botão **Desfazer** exibe confirmação avisando que a operação será removida da fila de envio e que os registros locais absorvidos só reaparecerão ao reimportar o ZIP.
