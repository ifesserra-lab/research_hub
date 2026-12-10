# Feature Specification: Curadoria Não Bloqueante para Campos Não Aceitos e Operações Inválidas

**Feature Branch**: `052-curation-nonblocking-validation`  
**Created**: 2026-12-10  
**Status**: Draft  
**Input**: Impedir que edição em campo não aceito pelo `horizon_etl` trave o envio de todas as correções de curadoria [Issue #12]: Na edição da aba Horizon, só gravar operação de curadoria para os 6 campos aceitos pelo `horizon_etl` (spec 046: `person.campus`, `research_group.campus`, `initiative.campus`, `person.name`, `organization.name`, `initiative.status`), permitindo que edições em outros campos atualizem apenas a base local (ou avisando na tela) sem travar a fila. No envio ao GitHub (`upload_horizon_v2_curation_with_options` / `build_curations_json`), validar apenas operações `pending` (não revalidar operações já `sent`/`applied`/`invalid`), e quando houver operação `pending` inválida não bloquear as válidas — enviar as válidas e listar as inválidas para o curador corrigir ou desfazer. Permitir também descartar localmente operações marcadas como `invalid` pelo `curation_report.json` na tela `/horizon/curadoria`.

## Clarifications

### Session 2026-12-10

- Q: Ao editar campos que o `horizon_etl` não aceita na tela de formulário da aba Horizon (ex.: `resume` de um pesquisador), como a interface deve orientar o curador? → A: Permitir editar qualquer campo localmente, exibir um aviso discreto informando quais campos sincronizam com o `horizon_etl` e exigir o campo "Motivo" apenas quando pelo menos um dos 6 campos aceitos for alterado.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Gravar operações de curadoria apenas para os 6 campos aceitos pelo `horizon_etl` (Priority: P1)

Quando o curador edita um registro na aba Horizon, apenas alterações nos 6 campos aceitos pelo `horizon_etl` (`person.campus`, `research_group.campus`, `initiative.campus`, `person.name`, `organization.name`, `initiative.status`) geram operações `set_field` na fila de curadoria. Se o curador editar outro campo (por exemplo, o resumo de um pesquisador), a alteração atualiza normalmente a base local sem gerar uma operação inválida que futuramente travaria o envio ao GitHub, e a interface informa de forma clara quais campos são sincronizáveis com o Horizon.

**Why this priority**: Elimina a origem principal do travamento: edições locais em campos auxiliares deixam de poluir ou bloquear a fila de curadoria.

**Independent Test**: Editar simultaneamente ou separadamente o resumo (`resume`) de um pesquisador e o `campus` de outro pesquisador; confirmar que a edição de `resume` altera a base local sem gravar operação em `hv2_curation_operations`, enquanto a edição de `campus` grava normalmente uma operação `pending`.

**Acceptance Scenarios**:

1. **Given** um pesquisador com `horizon_id`, **When** o curador altera apenas o campo `resume` (não aceito pelo `horizon_etl`), **Then** o campo `resume` é atualizado na base local, nenhuma operação `set_field` é gravada na fila de curadoria e o envio futuro ao GitHub não fica travado.
2. **Given** o curador altera no mesmo formulário o `campus` (aceito pelo `horizon_etl`) e o `resume` (não aceito) informando o motivo, **When** salva, **Then** ambos atualizam a base local, mas apenas `person.campus` gera operação `pending` na fila de curadoria.

---

### User Story 2 - Enviar operações `pending` válidas sem bloquear quando houver operação inválida ou histórica (Priority: P1)

Ao acionar o envio de correções ao GitHub na aba Horizon, o sistema valida **exclusivamente** as operações `pending` (nunca revalidando operações históricas já `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded`). Se existir mistura de operações `pending` válidas e inválidas (por exemplo, um registro antigo já na fila com campo não aceito ou dado sensível LGPD), o envio publica todas as operações `pending` válidas normalmente, promove apenas as enviadas para `sent`, preserva as inválidas em `pending` e exibe claramente ao curador a lista de operações inválidas ignoradas para que ele possa corrigir ou desfazer.

**Why this priority**: Garante que 1 operação problemática (nova ou legada) nunca impeça a entrega das demais correções válidas do curador.

**Independent Test**: Inserir na fila 2 operações `pending` válidas, 1 operação `pending` inválida (ex.: `person.resume` ou dado LGPD) e 1 operação histórica `invalid` vinda do `curation_report.json`. Acionar o envio ao GitHub e confirmar que: (1) o JSON enviado contém as 2 válidas (e não a inválida); (2) apenas as 2 válidas passam para `sent`; (3) o retorno lista a operação `pending` inválida ignorada com seu motivo; (4) a operação histórica `invalid` não bloqueia o envio.

**Acceptance Scenarios**:

1. **Given** existem operações `pending` válidas e uma operação histórica já marcada como `invalid` ou `sent`, **When** o curador envia ao GitHub, **Then** o envio conclui com sucesso sem revalidar a operação `invalid`/`sent`.
2. **Given** existem 5 operações `pending` válidas e 1 operação `pending` inválida (`person.resume`), **When** o curador envia ao GitHub, **Then** as 5 válidas são publicadas em `horizon_curations.json` e promovidas a `sent`, enquanto a inválida permanece `pending` e é listada no resultado para o curador desfazer ou corrigir.
3. **Given** todas as operações `pending` são inválidas (nenhuma válida para enviar), **When** o curador aciona o envio, **Then** nenhuma requisição de escrita é feita ao GitHub e o sistema informa o motivo de bloqueio de cada operação inválida.

---

### User Story 3 - Descartar localmente operações marcadas como `invalid` pelo relatório (Priority: P2)

Na tela de Operações de Curadoria (`/horizon/curadoria`), o curador pode descartar/remover localmente uma operação marcada como `invalid` pelo `curation_report.json` (além das operações `pending`), mantendo a lista organizada e sem pendências irrelevantes.

**Why this priority**: Dá ao curador um caminho direto na interface para limpar operações que já foram rejeitadas pelo `horizon_etl`.

**Independent Test**: Renderizar `/horizon/curadoria` com uma operação em status `invalid` e outra em `sent`; confirmar que o botão de descartar aparece para `invalid` (e não para `sent`) e aciona a remoção local da operação.

**Acceptance Scenarios**:

1. **Given** existe uma operação com status `invalid` na tela `/horizon/curadoria`, **When** o curador clica em "Descartar" e confirma, **Then** a operação é removida da tabela local `hv2_curation_operations` sem afetar as demais operações.

---

### Edge Cases

- **Operação `pending` com dado sensível LGPD misturada com operações válidas:** A operação com PII é retida localmente e listada como bloqueada, nunca entra no JSON enviado ao GitHub, enquanto as válidas são publicadas normalmente.
- **Operação `sent` antiga gravada antes da atualização:** Não é revalidada no envio seguinte; apenas operações `pending` recém-selecionadas passam pelo crivo de envio (mantendo no JSON remoto as operações que já estavam lá ou já enviadas).
- **Descartar operação `invalid`:** Diferente de desfazer `pending` `set_field` (que restaura `old_raw_value`), descartar uma operação `invalid` apenas remove o registro da fila local `hv2_curation_operations`, pois o pacote canônico já a rejeitou.
- **Edição exclusiva de campos não aceitos no formulário da aba Horizon:** Quando o usuário edita apenas campos locais (ex.: `resume`), o motivo (`reason`) não precisa bloquear o salvamento local.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Na edição de registros da aba Horizon (`apply_set_field_edit`), o sistema MUST gravar operações `set_field` apenas para os 6 pares `(entity_type, field)` aceitos pelo `horizon_etl` (spec 046): `person.campus`, `research_group.campus`, `initiative.campus`, `person.name`, `organization.name` e `initiative.status`.
- **FR-002**: Alterações em quaisquer outros campos da aba Horizon MUST atualizar normalmente a linha local correspondente sem gerar operação na tabela `hv2_curation_operations`; a tela de formulário MUST exibir um aviso discreto informando quais campos sincronizam com o `horizon_etl` e exigir o campo "Motivo" apenas quando pelo menos um dos 6 campos aceitos for alterado.
- **FR-003**: No fluxo de envio ao GitHub (`build_curations_json` / `upload_horizon_v2_curation_with_options`), o sistema MUST validar apenas as operações em status `pending`, nunca bloqueando o envio por causa de operações já em status `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded`.
- **FR-004**: Quando houver operações `pending` válidas e também operações `pending` inválidas (spec 046 ou LGPD), o sistema MUST enviar todas as válidas normalmente em `data/curation/horizon_curations.json`, promover apenas as enviadas para `sent`, manter as inválidas em `pending` e retornar a lista das operações inválidas ignoradas (com `op_id` e motivo) para exibição ao curador.
- **FR-005**: Quando todas as operações `pending` falharem na validação (zero operações `pending` válidas para enviar), o sistema MUST recusar o envio antes de qualquer chamada de escrita ao GitHub, listando os motivos das operações inválidas.
- **FR-006**: O sistema MUST permitir descartar localmente operações em status `invalid` (além de desfazer `pending`) via comando de remoção e botão na tela `/horizon/curadoria`.
- **FR-007**: A tela de envio (`SyncPanel.jsx`) MUST exibir de forma clara eventuais operações `pending` inválidas que ficaram retidas localmente após um envio parcial bem-sucedido.

### Key Entities *(include if feature involves data)*

- **Operação Ignorada no Envio (`SkippedCurationOperation`)**: Estrutura retornada junto ao `UploadResult` informando `op_id`, resumo da operação e `reason` da rejeição local para operações `pending` não enviadas.

## Assumptions

- Operações históricas já marcadas como `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded` nunca precisam ser reenviadas em novos envios de `horizon_curations.json` (operações já enviadas ao repositório remoto permanecem preservadas via união com o arquivo da branch base).
- Quando um registro já possui operações válidas na fila local, a adição de uma edição local em campo não aceito (ex.: `resume`) não altera nem remove essas operações válidas.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das edições em campos não aceitos pelo `horizon_etl` (ex.: `person.resume`) atualizam a base local sem gerar operação na fila de curadoria e sem travar envios futuros.
- **SC-002**: Em lotes contendo operações `pending` válidas e inválidas (ou operações históricas `invalid`/`sent`), 100% das operações `pending` válidas são publicadas e promovidas a `sent`, enquanto 100% das inválidas permanecem retidas localmente e são listadas ao usuário.
- **SC-003**: 100% das operações marcadas como `invalid` pelo `curation_report.json` podem ser descartadas diretamente na tela `/horizon/curadoria`.
