# Feature Specification: Leitura de `curation_report.json` e Reaplicação Local de Operações Pendentes/Enviadas

**Feature Branch**: `048-curation-report-reapply`  
**Created**: 2026-12-09  
**Status**: Draft  
**Input**: Curadoria como fonte de verdade (5/5) [Issue #8]: Ao importar um novo `exports_canonical.zip` na aba Horizon, ler o arquivo `curation_report.json` da raiz do zip e atualizar o status de cada operação `sent` pelo `outcome` casando por `op_id` (`applied`, `already_matched`, `conflict` mantendo a correção ativa e exibindo `source_value` para revisão, `invalid` exibindo `reason`, `missing_record`, `superseded`). Quando o relatório informar `resolved_horizon_id` (alias resolvido), atualizar o `horizon_id` da operação local. Ao final da importação, reaplicar na base local as operações `pending` e `sent` para que o curador continue visualizando os dados corrigidos.

## Clarifications

### Session 2026-12-09

- Q: Ao importar um novo `exports_canonical.zip`, como o sistema deve tratar a reaplicação local de operações que receberam `outcome = "conflict"` no `curation_report.json`? → A: Reaplicar localmente `pending`, `sent` e `conflict` em ordem cronológica (mantendo a correção ativa e exibindo `source_value` para revisão).
- Q: Quando o `curation_report.json` informar um `resolved_horizon_id` (alias resolvido) para uma operação, o novo identificador deve ser atualizado apenas nessa operação ou também propagado para outras operações locais abertas (`pending`/`sent`) que ainda apontem para o `horizon_id` antigo? → A: Atualizar `horizon_id` na operação casada por `op_id` e propagar o mesmo alias para outras operações locais `pending`/`sent` com o `horizon_id` antigo.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Processar `curation_report.json` ao importar novo `exports_canonical.zip` (Priority: P1)

Ao importar um novo pacote `exports_canonical.zip` na aba Horizon (manualmente ou via GitHub), o sistema lê o arquivo `curation_report.json` na raiz do pacote (quando presente), casa cada entrada com as operações locais em status `sent` pelo identificador `op_id` e atualiza automaticamente o status local conforme o `outcome` retornado pelo processo canônico (`applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded`), além de armazenar o `source_value` (para `conflict`) e o `reason` (para `invalid`) para revisão na tela de operações de curadoria.

**Why this priority**: Fecha o ciclo completo de retorno entre o processo canônico (`horizon_etl`) e o aplicativo do curador, dando visibilidade real do que foi aceito, conflitou ou foi rejeitado sem exigir conferência manual de arquivos externos.

**Independent Test**: Importar um `exports_canonical.zip` contendo um `curation_report.json` com entradas para operações locais `sent` cobrindo cada `outcome` (`applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`) e verificar que cada operação tem seu status e metadados de revisão (`source_value` / `reason`) atualizados corretamente, e exibidos na tela de operações de curadoria.

**Acceptance Scenarios**:

1. **Given** existem operações locais com status `sent` e o novo `exports_canonical.zip` contém `curation_report.json` na raiz, **When** o curador importa o pacote na aba Horizon, **Then** cada operação `sent` cujo `op_id` aparece no relatório tem seu status atualizado para o `outcome` correspondente (`applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded`).
2. **Given** o relatório indica `outcome = "conflict"` acompanhado de `source_value`, **When** a importação termina, **Then** a operação passa a `conflict`, mantém a correção ativa visível e exibe o `source_value` na tela de operações para que o curador revise a divergência com a fonte original.
3. **Given** o relatório indica `outcome = "invalid"` acompanhado de `reason`, **When** a importação termina, **Then** a operação passa a `invalid` e exibe o motivo (`reason`) retornado pelo relatório na tela de operações.
4. **Given** o pacote `exports_canonical.zip` importado é de uma versão anterior e não contém `curation_report.json`, **When** o curador importa o pacote, **Then** a importação ocorre normalmente sem erro e os status das operações locais não são perdidos.

---

### User Story 2 - Atualizar `horizon_id` quando o relatório informar alias resolvido (`resolved_horizon_id`) (Priority: P2)

Quando o `curation_report.json` informar `resolved_horizon_id` diferente do `horizon_id` originalmente gravado na operação local (por exemplo, após uma fusão de registros gerar um alias canônico), o sistema atualiza o `horizon_id` (e, em operações de fusão, o `keep_horizon_id`) da operação local para o identificador canônico resolvido, preservando a rastreabilidade futura.

**Why this priority**: Garante que operações vinculadas a um identificador antigo continuem apontando para o registro canônico vigente após fusões aplicadas pelo `horizon_etl`.

**Independent Test**: Importar um `exports_canonical.zip` cujo `curation_report.json` retorna `resolved_horizon_id` diferente do `horizon_id` local de uma operação `sent` e verificar que o `horizon_id` da operação é atualizado para o valor resolvido.

**Acceptance Scenarios**:

1. **Given** uma operação local `sent` referencia `person:lattes:antigo` e o `curation_report.json` retorna `resolved_horizon_id = "person:lattes:canonico"`, **When** o pacote é importado, **Then** o `horizon_id` da operação local é atualizado para `person:lattes:canonico`.
2. **Given** o relatório não informa `resolved_horizon_id` (ou informa valor vazio/igual), **When** o pacote é importado, **Then** o `horizon_id` original da operação local permanece inalterado.

---

### User Story 3 - Reaplicar operações `pending` e `sent` na base local após cada importação (Priority: P1)

Ao final da importação de um novo `exports_canonical.zip` na aba Horizon, todas as operações locais ainda abertas — com status `pending` (ainda não enviadas) ou `sent` (enviadas, mas ainda não refletidas no relatório do novo pacote) — são reaplicadas automaticamente em ordem cronológica sobre os dados recém-importados, tanto para alterações de campo (`set_field`) quanto para fusões (`merge`), garantindo que o curador nunca perca a visualização de suas correções ao atualizar a base.

**Why this priority**: É o que torna a curadoria verdadeiramente contínua: importar uma nova coleta do `horizon_etl` não apaga visualmente o trabalho pendente ou em revisão via Pull Request.

**Independent Test**: Registrar uma alteração `set_field` (`pending`) e uma fusão `merge` (`sent`, ainda ausente do `curation_report.json`), reimportar um `exports_canonical.zip` com os dados crus originais e verificar que, ao final da importação, o campo editado permanece corrigido e os registros fundidos permanecem unificados na base local, com resumo da reconciliação exibido ao curador.

**Acceptance Scenarios**:

1. **Given** existem operações locais `pending` (`set_field` de campo escalar e relacional como `campus`, além de `merge`), **When** o curador importa um novo `exports_canonical.zip`, **Then** após o carregamento das tabelas do pacote, todas as operações `pending` são reaplicadas em ordem cronológica sobre os registros correspondentes por `horizon_id`.
2. **Given** existe uma operação local `sent` que ainda não consta no `curation_report.json` do pacote importado (ex.: PR ainda aberto), **When** o pacote é importado, **Then** essa operação permanece `sent` e é reaplicada na base local ao final da importação.
3. **Given** uma operação `sent` recebeu `outcome = "applied"` ou `"already_matched"` ou `"invalid"` ou `"superseded"` ou `"missing_record"` no `curation_report.json`, **When** o pacote é importado, **Then** ela não é reaplicada localmente como pendência (pois já foi resolvida pelo pacote canônico ou descartada).
4. **Given** uma operação `pending` ou `sent` aponta para um `horizon_id` que não existe no novo pacote importado, **When** o pacote é importado, **Then** a importação não falha; a operação é ignorada com segurança na reaplicação local e contabilizada no resumo de importação.

---

### Edge Cases

- O `curation_report.json` está ausente na raiz do ZIP (ex.: pacote antigo ou gerado sem curadoria): importação prossegue normalmente, sem erro, e ainda reaplica operações `pending` e `sent`.
- O `curation_report.json` existe mas está vazio ou contém `results`/`operations` vazios: tratado como zero atualizações de status, sem abortar a importação.
- O `curation_report.json` contém `op_id` desconhecido (ex.: operação criada por outro curador em outra máquina): ignorado silenciosamente sem erro.
- Uma operação local `set_field` relacional (`campus`) é reaplicada após nova importação: o valor local da coluna é atualizado mantendo o formato esperado pela interface (com `id`, `name` e `horizon_id` do campus de destino no novo pacote).
- Uma operação local `merge` é reaplicada após nova importação onde os registros duplicados ainda existem no pacote: os registros absorvidos são novamente fundidos no registro mantido (`keep_horizon_id`) usando o mesmo comportamento da fusão local.
- Uma operação `sent` cujo `outcome` no relatório é `conflict`: mantém o status `conflict` com `source_value` gravado e a correção continua visível (ou destacada para revisão do curador) na tela de operações.
- Importação do Horizon legado (fora da aba Horizon v2), SRC ou Egressos: completamente inalterada.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Durante a importação de um `exports_canonical.zip` na aba Horizon (tanto por arquivo local quanto via download do GitHub), o sistema MUST verificar se existe o arquivo `curation_report.json` na raiz do pacote.
- **FR-002**: Quando `curation_report.json` estiver presente, o sistema MUST ler suas entradas de resultado e, para cada operação local atualmente em status `sent` cujo `op_id` coincida, atualizar o status conforme o `outcome` informado: `applied`, `already_matched`, `conflict`, `invalid`, `missing_record` ou `superseded`.
- **FR-003**: Para entradas com `outcome = "conflict"`, o sistema MUST persistir o `source_value` informado pelo relatório na operação local e manter a correção ativa visível para revisão do curador.
- **FR-004**: Para entradas com `outcome = "invalid"`, o sistema MUST persistir o `reason` informado pelo relatório na operação local para exibição ao curador.
- **FR-005**: Sempre que uma entrada do `curation_report.json` informar `resolved_horizon_id` não vazio e distinto do `horizon_id` da operação local casada por `op_id`, o sistema MUST atualizar o `horizon_id` da operação local para o `resolved_horizon_id` e propagar o mesmo alias (`horizon_id` antigo → `resolved_horizon_id`) para quaisquer outras operações locais em status `pending` ou `sent` que ainda referenciem o `horizon_id` antigo.
- **FR-006**: A ausência de `curation_report.json` no pacote ZIP ou a presença de `op_id`s que não existem na base local MUST NOT causar falha na importação.
- **FR-007**: Ao final da importação das tabelas do `exports_canonical.zip` na aba Horizon, o sistema MUST reaplicar automaticamente na base local, em ordem cronológica crescente (`created_at`), todas as operações locais cujo status final seja `pending`, `sent` ou `conflict` (tanto `set_field`, incluindo campos relacionais por `horizon_id`, quanto `merge`), garantindo que a correção em conflito permaneça ativa enquanto o curador revisa o `source_value`.
- **FR-008**: Operações `pending` ou `sent` cujo `horizon_id` alvo (ou destino relacional) não exista no pacote recém-importado MUST ser ignoradas com segurança durante a reaplicação local sem interromper a importação, sendo contabilizadas no resumo retornado.
- **FR-009**: O resumo da importação da aba Horizon MUST incluir um relatório conciso da reconciliação de curadoria (se `curation_report.json` foi encontrado, quantas operações tiveram status atualizado por `outcome`, quantos aliases foram resolvidos e quantas operações `pending`/`sent` foram reaplicadas localmente).
- **FR-010**: A tela de Operações de Curadoria (`/horizon/curadoria`) MUST exibir os novos status retornados pelo relatório (`applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`), bem como o `source_value` em operações `conflict` e o motivo de rejeição (`report_reason`) em operações `invalid`, além de permitir filtrar por todos os status relevantes.
- **FR-011**: O fluxo de importação do Horizon legado, SRC, Egressos e Egressos — Dados MUST permanecer 100% inalterado.

### Key Entities *(include if feature involves data)*

- **Relatório de Curadoria (`curation_report.json`)**: Arquivo opcional na raiz do `exports_canonical.zip` produzido pelo `horizon_etl`, contendo resultados por `op_id` com `outcome` (`applied`, `already_matched`, `conflict`, `invalid`, `missing_record`, `superseded`), `resolved_horizon_id` opcional, `source_value` opcional (em `conflict`) e `reason` opcional (em `invalid`).
- **Operação de Curadoria Local (`hv2_curation_operations`)**: Registro persistente preservado entre reimportações, atualizado com `status`, `horizon_id` (quando resolvido por alias), `report_outcome`, `report_reason` e `report_source_value`.
- **Resumo de Reconciliação de Curadoria**: Estrutura retornada junto ao resumo de importação informando presença do relatório, contagens de atualização por `outcome`, aliases atualizados e operações reaplicadas/ignoradas localmente.

## Assumptions

- O esquema local de `hv2_curation_operations` já possui as colunas `report_outcome`, `report_reason`, `report_source_value` e a restrição de `status` aceitando `pending`, `sent`, `applied`, `already_matched`, `conflict`, `invalid`, `missing_record` e `superseded` (preparadas na etapa 2/5), dispensando novas migrações de banco.
- O formato do `curation_report.json` gerado pelo `horizon_etl` pode trazer a lista de resultados em uma chave `results` ou `operations` (ou lista raiz); aceitar os formatos esperados de forma tolerante evita acoplamento frágil.
- Operações com `outcome = "conflict"` são mantidas ativas na visualização local porque o `horizon_etl` aplica a curadoria como fonte de verdade sinalizando a divergência para revisão humana; caso o registro no novo ZIP já traga o valor curado, nada precisa ser sobrescrito, e caso contrário a revisão fica evidente na tela de operações com `source_value`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das operações `sent` presentes em `curation_report.json` têm seu status (e `source_value`/`reason`/`resolved_horizon_id` quando informados) atualizados automaticamente durante a importação do `exports_canonical.zip`.
- **SC-002**: 100% das operações `pending` e `sent` aplicáveis (tanto `set_field` escalar/relacional quanto `merge`) permanecem visíveis na base local imediatamente após a importação de um novo `exports_canonical.zip`, sem ação manual do curador.
- **SC-003**: Importações de pacotes sem `curation_report.json` ou contendo `op_id`s de outros curadores concluem com 0 erros e preservam integralmente o histórico local de curadoria.
- **SC-004**: Na tela de Operações de Curadoria, o curador identifica imediatamente qualquer operação `conflict` (com `source_value` da fonte) ou `invalid` (com `reason` do ETL) em menos de 5 segundos.
