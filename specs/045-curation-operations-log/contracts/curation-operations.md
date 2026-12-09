# Contract: Operações de Curadoria (`set_field`), Seletor Relacional e Tela de Histórico

**Feature**: `045-curation-operations-log` (Issue #5 — Curadoria como fonte de verdade 2/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Edição de Registro Horizon v2 (`PUT /horizon-v2/:entity/:id` → `hv2_update_entity`)

### Entrada

```json
{
  "name": "João da Silva",
  "campus": "campus:vitoria",
  "_curation_reason": "Lotado no campus Vitória desde 2024"
}
```

- `frontend/src/services/api.js` extrai `_curation_reason` do corpo (removendo-o do `payload`) e o envia como argumento `reason` ao comando Tauri `hv2_update_entity(entity, id, payload, reason)`.
- O backend lê `author` de `state.require_session()?.username`.

### Comportamento & Erros

- Se houver campos alterados e `reason` for vazio/ausente: retorna erro `validation` (`"O motivo da correção (reason) é obrigatório."`) sem alterar o banco.
- Se o registro editado não tiver `horizon_id`: retorna erro `validation`.
- Se um campo relacional (`campus`, `research_group`, `organization`) apontar para destino sem `horizon_id` ou inexistente: retorna erro `validation`.
- Em sucesso: retorna o `Record` atualizado da tabela `hv2_*` (mesmo contrato de retorno anterior).

## 2. Listar Operações de Curadoria (`GET /horizon-v2/curation/operations?status=...` → `hv2_list_curation_operations`)

### Entrada

- `status` (opcional): `"pending"` | `"sent"` | `"applied"` | `"conflict"` (omitido = retorna todos).

### Saída

```json
{
  "items": [
    {
      "op_id": "6f1c1234-5678-4abc-9def-0123456789ab",
      "op": "set_field",
      "entity_type": "person",
      "horizon_id": "person:lattes:0059221043399777",
      "target_route": "researchers",
      "field": "campus",
      "old_value": "campus:serra",
      "new_value": "campus:vitoria",
      "reason": "Lotado no campus Vitória desde 2024",
      "author": "admin@admin.com",
      "created_at": "2026-12-09T14:00:00Z",
      "status": "pending"
    }
  ],
  "counts": {
    "total": 4,
    "pending": 2,
    "sent": 1,
    "applied": 1,
    "conflict": 0
  }
}
```

## 3. Desfazer Operação Pendente (`DELETE /horizon-v2/curation/operations/:opId` → `hv2_undo_curation_operation`)

- Remove a operação com `op_id` e restaura o valor original (`old_raw_value`) na tabela `hv2_*` atomicamente.
- Se `op_id` não existir: `not_found`.
- Se `status !== "pending"`: `validation` (`"Apenas operações pendentes podem ser desfeitas."`).

## 4. Opções de Campos Relacionais (`GET /horizon-v2/curation/relational-options?target=...` → `hv2_relational_options`)

- `target`: `"campuses"` | `"groups"` | `"organizations"`.
- Saída: lista ordenada por `name ASC`:

```json
[
  { "id": 1, "name": "Campus Serra", "horizon_id": "campus:serra" },
  { "id": 2, "name": "Campus Vitória", "horizon_id": "campus:vitoria" }
]
```

## 5. Contrato de Interface

- **`EntityForm.jsx` (quando `showHorizonId && isEditing`):**
  - Exibe campo obrigatório **"Motivo da correção"** (`reason`) acima dos botões de ação.
  - Para campos relacionais (`campus`, `research_group`, `organization`), renderiza `<select>` carregado via `/horizon-v2/curation/relational-options` exibindo `Nome (horizon_id)` e mantendo os links de visualização.
- **`CurationOperationsPage.jsx` (`/horizon/curadoria`, acessível pelo menu de `HorizonDashboard.astro`):**
  - Filtros de status (`Todos`, `Pendentes`, `Enviadas`, `Aplicadas`, `Conflitos`) com contadores.
  - Tabela exibindo entidade, `horizon_id`, campo, `old_value` → `new_value`, motivo, autor, data UTC e badge de status.
  - Botão **Desfazer** visível/habilitado apenas quando `status === 'pending'`, com confirmação antes de reverter.
