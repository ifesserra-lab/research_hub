# Research: Curadoria Não Bloqueante para Campos Não Aceitos e Operações Inválidas

**Feature**: `052-curation-nonblocking-validation` (Issue #12)  
**Date**: 2026-12-10

## Decisions

### R1 — Edição de campos não aceitos pelo `horizon_etl` em `apply_set_field_edit`
- **Decision**: Separar as alterações detectadas em `apply_set_field_edit` (`src-tauri/src/curation_domain.rs`) em dois conjuntos usando `etl_accepts_set_field(entity_type, col)`: `etl_changes` (os 6 pares aceitos pela spec 046) e `local_only_changes` (demais campos, ou qualquer campo quando `entity_type == "advisorship"`). Atualizar sempre todas as colunas alteradas na tabela local `hv2_*`. Exigir `reason` e `horizon_id` e gravar/consolidar linhas em `hv2_curation_operations` **somente** quando `!etl_changes.is_empty()`.
- **Rationale**: Evita tanto o bloqueio atual (erro `AppError::Validation` impedindo editar campos locais como `person.resume`) quanto a gravação de operações inválidas na fila de curadoria. Também unifica naturalmente o tratamento de `advisorship` introduzido na Issue #14.
- **Alternatives considered**: (1) Recusar edição em campos fora da lista de 6 — rejeitado porque impede correções locais úteis sem sincronização ETL; (2) Gravar todas as alterações e filtrar depois — rejeitado porque polui `hv2_curation_operations` com pendências que nunca serão aceitas.

### R2 — Validação exclusiva de `pending` e envio não bloqueante no GitHub
- **Decision**: Introduzir `SkippedCurationOperation { op_id, summary, reason }` e `partition_pending_operations_for_upload(local_ops)` em `src-tauri/src/curation_domain.rs`. No envio (`upload_horizon_v2_curation_with_options` em `src-tauri/src/sync_github.rs`), validar exclusivamente operações com `status == "pending"`. Operações já em `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded` nunca são revalidadas nem bloqueiam o envio. Quando houver ao menos uma operação `pending` válida, `build_curations_json` recebe apenas as válidas (unindo-as por `op_id` com o `horizon_curations.json` remoto), somente seus `op_id`s são promovidos para `sent` após o commit remoto, e as `pending` inválidas retornam em `UploadResult.skipped_operations` mantendo `status = "pending"`. Quando **todas** as `pending` forem inválidas, retornar `AppError::Validation` antes de qualquer chamada HTTP.
- **Rationale**: Uma única operação `pending` legada (ex.: criada antes da regra da spec 046 ou contendo dado sensível LGPD) ou uma operação histórica `invalid` não pode paralisar todas as demais correções válidas. Ao mesmo tempo, operações já enviadas continuam preservadas no repositório remoto via união com `remote_bytes`.
- **Alternatives considered**: Bloquear o lote inteiro se qualquer `pending` falhar — rejeitado explicitamente pela Issue #12; remover automaticamente operações inválidas no envio — rejeitado porque o curador precisa vê-las e decidir corrigir ou desfazer.

### R3 — Descarte local de operações marcadas como `invalid`
- **Decision**: Estender `undo_pending_operation` em `src-tauri/src/curation_domain.rs` (e, portanto, o comando `DELETE /horizon-v2/curation/operations/:opId`) para aceitar `status == "invalid"` além de `status == "pending"`. Quando `status == "invalid"`, remover apenas a linha de `hv2_curation_operations` sem restaurar `hv2_*`.
- **Rationale**: Operações `invalid` já foram rejeitadas pelo `curation_report.json` do `horizon_etl`; descartá-las localmente limpa a fila em `/horizon/curadoria` sem reverter edições locais ou criar novos comandos IPC desnecessários.
- **Alternatives considered**: Criar uma nova rota `POST /horizon-v2/curation/operations/:opId/discard` — desnecessário, pois a semântica de `DELETE` sobre uma operação rejeitada já expressa remoção local, mantendo a superfície de `api.js` mínima.

### R4 — Experiência no Front-end (`EntityForm.jsx`, `SyncPanel.jsx`, `CurationOperationsPage.jsx`)
- **Decision**:
  1. `EntityForm.jsx`: Identificar os 6 campos aceitos por `entity_type` (derivado do prefixo de `horizon_id` ou prop/rota quando aplicável), exibir um aviso discreto (`data-testid="horizon-etl-fields-notice"`) informando quais campos sincronizam com o `horizon_etl`, e exigir "Motivo da correção" somente quando pelo menos um dos campos aceitos pelo ETL foi alterado.
  2. `SyncPanel.jsx`: Exibir bloco de alerta (`data-testid="skipped-curation-ops"`) quando `res.skipped_operations` vier preenchido após um envio parcial, listando `op_id`/`summary`/`reason` e orientando o curador para `/horizon/curadoria`.
  3. `CurationOperationsPage.jsx`: Exibir botão **"Descartar"** para linhas com `status === 'invalid'` (com confirmação), acionando `DELETE /horizon-v2/curation/operations/:opId`.
- **Rationale**: Mantém 100% da regra de negócio e validação final em Rust, oferecendo feedback claro e previsível ao curador.
- **Alternatives considered**: Ocultar aviso no formulário — rejeitado na clarificação (Opção A escolhida).
