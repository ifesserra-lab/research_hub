# Contracts: Curadoria Não Bloqueante (Issue #12)

## 1. `PUT /horizon-v2/:route/:id` (`apply_set_field_edit`)
- **Input**: Payload JSON com campos editados e `_curation_reason` opcional quando apenas campos fora da allowlist do `horizon_etl` mudarem.
- **Behavior**:
  - Atualiza todas as colunas alteradas na tabela local `hv2_*`.
  - Se houver ao menos 1 campo alterado dentre os 6 aceitos pelo `horizon_etl` (`person.campus`, `research_group.campus`, `initiative.campus`, `person.name`, `organization.name`, `initiative.status`) e `entity_type != "advisorship"`: exige `_curation_reason` não vazio e `horizon_id`, gravando/consolidando operação `pending`.
  - Se nenhum campo aceito pelo `horizon_etl` foi alterado: não exige `_curation_reason` e não grava operação em `hv2_curation_operations`.

## 2. `POST /github/upload` (`project = "horizon_v2"`, `upload_horizon_v2_curation_with_options`)
- **Success Response (`200` / `UploadResult`)**:
  ```json
  {
    "commit_sha": "...",
    "html_url": "...",
    "replaced": false,
    "branch": "curation/...",
    "created_branch": true,
    "sent_operations": 2,
    "skipped_operations": [
      {
        "op_id": "uuid-invalid",
        "summary": "person.resume (person:1)",
        "reason": "Operação 'uuid-invalid' (person.resume) não pertence à lista de campos aceitos pelo horizon_etl (spec 046)."
      }
    ]
  }
  ```
  - `skipped_operations` é omitido quando vazio.
  - Operações históricas (`sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`) nunca bloqueiam e não entram em `skipped_operations`.
- **Error Response (`Validation`)**:
  - Se não houver nenhuma operação `pending`, ou se todas as operações `pending` falharem na validação, retorna erro de validação antes de qualquer chamada HTTP ao GitHub.

## 3. `DELETE /horizon-v2/curation/operations/:opId` (`undo_pending_operation`)
- **Allowed statuses**: `pending` e `invalid`.
- **Behavior**:
  - `pending`: comportamento existente (restaura `old_raw_value` em `hv2_*` para `set_field` e remove a operação).
  - `invalid`: remove apenas a operação de `hv2_curation_operations` sem alterar `hv2_*`.
  - Outros status (`sent`, `applied`, etc.): retorna erro de validação.

## 4. UI Contracts
- `EntityForm.jsx`:
  - Exibe aviso `data-testid="horizon-etl-fields-notice"` quando `showHorizonId && isEditing && !isAdvisorshipRecord`.
  - Campo "Motivo da correção" obrigatório apenas quando algum campo aceito pelo `horizon_etl` foi alterado.
- `SyncPanel.jsx`:
  - Quando `res.skipped_operations?.length > 0`, renderiza alerta `data-testid="skipped-curation-ops"` listando cada operação ignorada e seu motivo.
- `CurationOperationsPage.jsx`:
  - Para linhas com `op.status === 'invalid'`, renderiza botão **"Descartar"** que confirma e chama `DELETE /horizon-v2/curation/operations/${op.op_id}`.
