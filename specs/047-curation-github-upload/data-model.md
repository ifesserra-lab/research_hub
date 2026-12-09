# Data Model: Envio de Operações de Curadoria ao `horizon_etl` (`horizon_curations.json`)

**Feature**: `047-curation-github-upload` (Issue #7 — Curadoria como fonte de verdade 4/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

Nenhuma nova migração SQLite é necessária. Utiliza a tabela `hv2_curation_operations` existente (migração `011`).

## 1. Formato Público de `data/curation/horizon_curations.json`

```json
{
  "format_version": 1,
  "operations": [
    {
      "op_id": "6f1c1234-5678-4abc-9def-0123456789ab",
      "op": "set_field",
      "entity_type": "person",
      "horizon_id": "person:lattes:0059221043399777",
      "field": "campus",
      "old_value": "campus:serra",
      "new_value": "campus:vitoria",
      "reason": "Lotado no campus Vitória desde 2024",
      "author": "admin",
      "created_at": "2026-12-09T14:00:00Z"
    },
    {
      "op_id": "7a2b5678-1234-4def-8abc-9876543210fe",
      "op": "merge",
      "entity_type": "person",
      "keep_horizon_id": "person:lattes:0059221043399777",
      "merged_horizon_ids": ["person:lattes:9999888877776666"],
      "reason": "Duplicata no SigPesq",
      "author": "admin",
      "created_at": "2026-12-09T15:00:00Z"
    }
  ]
}
```

- Campos internos locais (`status`, `target_route`, `old_raw_value`, `report_*`, `updated_at`) **nunca** são serializados no arquivo público.
- Ordenação determinística: `created_at ASC`, desempate `op_id ASC`.
- União com arquivo remoto: operações já presentes em `data/curation/horizon_curations.json` na branch base são preservadas; em caso de mesmo `op_id`, a versão local prevalece.

## 2. Allowlist da Spec 046 (`horizon_etl`)

### Operações `set_field`

| `entity_type` | `field` | Regra para `new_value` |
|---------------|---------|------------------------|
| `person` | `campus` | String não vazia iniciando com `campus:` |
| `research_group` | `campus` | String não vazia iniciando com `campus:` |
| `initiative` | `campus` | String não vazia iniciando com `campus:` |
| `person` | `name` | Texto não vazio |
| `organization` | `name` | Texto não vazio |
| `initiative` | `status` | Um de: `Active`, `Concluded`, `In Progress`, `Cancelled`, `Unknown` |

### Operações `merge`

- `entity_type` ∈ `{"person", "organization", "research_group"}`
- `keep_horizon_id` não vazio
- `merged_horizon_ids` lista não vazia, sem duplicatas e sem conter `keep_horizon_id`

## 3. Regras LGPD Pré-Envio

Campos inspecionados: `new_value`, `old_value` e `reason`.
- Bloqueia CPF (`NNN.NNN.NNN-NN` ou 11 dígitos isolados).
- Bloqueia telefone (`(DD) 9NNNN-NNNN`, `(DD) NNNN-NNNN`, `+55 ...`, `DD 9NNNN-NNNN`, `9NNNN-NNNN`).
- Bloqueia e-mail (`local@dominio.tld`).
- `author`: sanitizado removendo `@dominio` caso contenha `@`.

## 4. Transição de Status Local

- Antes do upload: operações novas têm `status = 'pending'`.
- Se existir 0 operações `pending`: upload recusado com `AppError::Validation`.
- Após commit remoto bem-sucedido: todas as operações `pending` incluídas passam para `status = 'sent'`.
- Em falha remota: nenhuma linha em `hv2_curation_operations` é alterada.
