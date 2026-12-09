# Feature Specification: Registro de Correções como Operações de Curadoria (`set_field`)

**Feature Branch**: `045-curation-operations-log`  
**Created**: 2026-12-09  
**Status**: Draft  
**Input**: User description: "Curadoria como fonte de verdade (2/5) [Issue #5]: Toda edição de campo na aba Horizon deve gravar, além de alterar a linha local, uma operação de curadoria em uma nova tabela local com op_id (UUID), op (set_field), entity_type, horizon_id, field, old_value (valor original do zip importado), new_value, reason (texto livre obrigatório), author (usuário local), created_at (UTC ISO 8601) e status (pending, sent, applied, conflict). Campos relacionais (ex.: campus de um pesquisador, grupo de uma iniciativa) devem guardar o horizon_id do registro apontado em new_value. Criar tela para listar operações com filtro por status e permitir desfazer operações pending."

## Clarifications

### Session 2026-12-09

- Q: Quando o curador edita o mesmo campo do mesmo registro mais de uma vez enquanto a operação ainda está `pending` (antes de enviar ao GitHub), o sistema deve consolidar na operação pendente existente ou criar uma nova linha no histórico? (FR-004) → A: Consolidar na operação `pending` existente do mesmo `(entity_type, horizon_id, field)` mantendo `old_value` original do ZIP e atualizando `new_value`, `reason` e `created_at` (removendo-a se `new_value` voltar a ser igual a `old_value`).
- Q: Qual valor de `entity_type` deve ser gravado nas operações de curadoria para registros de Pesquisadores e Estudantes? (FR-001) → A: Usar sempre o `entity_type` canônico do `horizon_etl` (`"person"` para pesquisadores e estudantes, `"research_group"` para grupos, `"campus"` para campi, `"initiative"` para iniciativas, etc.).
- Q: Na tela de edição de um registro da aba Horizon, como o curador deve alterar campos relacionais (como `campus`, `research_group` e `organization`, que hoje aparecem apenas como vínculos somente leitura)? (FR-007) → A: Exibir um seletor (dropdown) nos campos relacionais (`campus`, `research_group`, `organization`) populado com os registros locais da entidade de destino (nome + `horizon_id`), gravando automaticamente o `horizon_id` em `new_value`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Registrar cada edição de campo como operação `set_field` com motivo obrigatório (Priority: P1)

Um curador autenticado edita um ou mais campos de um registro na aba Horizon (por exemplo, corrige o nome de um pesquisador ou altera o status de uma iniciativa). Ao salvar a alteração, o sistema exige que o curador informe o motivo da correção (`reason`, texto livre obrigatório). Além de atualizar o registro exibido localmente na aba Horizon para que o curador veja o resultado imediato, o sistema grava uma operação `set_field` no histórico local de curadoria para cada campo efetivamente alterado, contendo identificador único (`op_id` UUID), tipo de entidade (`entity_type`), identidade estável do registro (`horizon_id`), nome do campo (`field`), valor original do pacote importado (`old_value`), novo valor (`new_value`), motivo (`reason`), autor autenticado (`author`), carimbo de data/hora em UTC ISO 8601 (`created_at`) e status inicial `pending`.

**Why this priority**: Esta é a peça central da Issue #5. O `horizon_etl` consome operações individuais de correção (o que mudou, em qual registro estável, de quanto para quanto e por quê), e não tabelas inteiras editadas. Sem o registro estruturado de cada edição com `old_value`, `new_value` e `reason`, não é possível enviar correções revisáveis nem detectar conflitos nas próximas rodadas semanais.

**Independent Test**: Editar um campo de um pesquisador com `horizon_id` preenchido na aba Horizon informando um motivo válido; confirmar que o valor local foi atualizado e que uma operação `set_field` com status `pending`, `op_id` UUID, `old_value` original, `new_value`, `reason`, `author` e `created_at` UTC ISO 8601 foi gravada no histórico local de curadoria.

**Acceptance Scenarios**:

1. **Given** um registro com `horizon_id` na aba Horizon (ex.: pesquisador `person:lattes:0059221043399777`) cujo campo `name` no pacote importado é `"João Silva"`, **When** o curador altera `name` para `"João da Silva"`, informa o motivo `"Nome completo conforme Lattes"` e salva, **Then** o registro local passa a exibir `"João da Silva"` e é gravada uma operação `set_field` com `entity_type = "person"`, `horizon_id = "person:lattes:0059221043399777"`, `field = "name"`, `old_value = "João Silva"`, `new_value = "João da Silva"`, `reason = "Nome completo conforme Lattes"`, `author` igual ao usuário autenticado, `created_at` em UTC ISO 8601 e `status = "pending"`.
2. **Given** que o curador alterou um ou mais campos no formulário de edição na aba Horizon, **When** tenta salvar deixando o campo de motivo (`reason`) vazio ou apenas com espaços, **Then** o sistema bloqueia o salvamento e apresenta mensagem clara informando que o motivo da correção é obrigatório.
3. **Given** que o curador abre o formulário de edição e salva sem modificar efetivamente nenhum campo, **When** aciona salvar, **Then** nenhuma operação de curadoria redundante é gravada no histórico.
4. **Given** que o curador altera dois campos distintos do mesmo registro em uma única edição (ex.: `name` e `status`), **When** informa o motivo e salva, **Then** o sistema grava duas operações `set_field` independentes (uma para cada campo modificado), ambas compartilhando o mesmo motivo, autor e registro.

---

### User Story 2 - Resolver campos relacionais para o `horizon_id` do registro apontado (Priority: P2)

Quando o curador corrige um campo relacional na aba Horizon — como o campus de um pesquisador, de um grupo de pesquisa ou de uma iniciativa, ou o grupo de pesquisa/organização de uma iniciativa — o sistema registra em `new_value` (e em `old_value`, quando disponível) o `horizon_id` estável do registro apontado (ex.: `campus:vitoria` em vez de `"Vitória"` ou `2`), garantindo que a operação seja compreendida pelo `horizon_etl` independentemente de mudanças de `id` numérico ou grafia do nome.

**Why this priority**: É requisito explícito da Issue #5 e condição obrigatória para que correções de vínculo (caso clássico: professor lotado no campus errado) sejam aplicadas corretamente pelo `horizon_etl` nas rodadas semanais.

**Independent Test**: Editar o campo `campus` de um pesquisador (originalmente vinculado a `campus:serra`) apontando para o campus Vitória (`campus:vitoria`) com motivo obrigatório e verificar que a operação gravada registra `field = "campus"`, `old_value = "campus:serra"` e `new_value = "campus:vitoria"` (nunca o nome textual nem o `id` numérico).

**Acceptance Scenarios**:

1. **Given** um pesquisador vinculado ao campus Serra (`campus:serra`) e o campus Vitória (`campus:vitoria`) existente na base da aba Horizon, **When** o curador altera o campus do pesquisador para Vitória e informa o motivo `"Lotado no campus Vitória desde 2024"`, **Then** a operação gravada registra `field = "campus"`, `old_value = "campus:serra"` e `new_value = "campus:vitoria"`, e a visualização local do pesquisador reflete o novo campus.
2. **Given** uma iniciativa vinculada a um grupo de pesquisa ou organização com `horizon_id` conhecido, **When** o curador altera esse vínculo para outro registro que possui `horizon_id`, **Then** `new_value` da operação armazena o `horizon_id` do registro de destino selecionado.
3. **Given** que o curador tenta apontar um campo relacional para um registro que não possui `horizon_id` associado, **When** tenta salvar a correção, **Then** o sistema impede a gravação de uma operação inválida e orienta o curador claramente sobre a ausência de `horizon_id` no registro de destino.

---

### User Story 3 - Consultar histórico de operações com filtro por status e desfazer operações pendentes (Priority: P2)

O curador precisa revisar todas as correções registradas na aba Horizon antes e depois de enviá-las ao `horizon_etl`. Em uma tela dedicada de **Operações de Curadoria** acessível pela navegação da aba Horizon, o curador visualiza a lista de operações registradas (mostrando registro/`horizon_id`, entidade, campo, valor anterior, novo valor, motivo, autor, data/hora e status), pode filtrar por status (`pending`, `sent`, `applied`, `conflict` ou todos) e pode **desfazer** qualquer operação cujo status ainda seja `pending`, revertendo o campo no registro local para o valor anterior e removendo a operação pendente do histórico.

**Why this priority**: Dá ao curador controle total e segurança antes do envio ao GitHub (Issue #7), permitindo auditar tudo que está pendente e corrigir enganos facilmente sem perder o histórico já enviado.

**Independent Test**: Criar duas operações `pending` em registros diferentes, abrir a tela de Operações de Curadoria, filtrar por status `pending` (e verificar filtro por `sent`/`applied`/`conflict`), acionar **Desfazer** em uma das operações `pending` e confirmar que ela deixa de constar na lista e que o campo do registro local volta ao valor anterior.

**Acceptance Scenarios**:

1. **Given** operações gravadas com diferentes status (`pending`, `sent`, `applied`, `conflict`), **When** o curador abre a tela de Operações de Curadoria na aba Horizon, **Then** vê todas as operações ordenadas da mais recente para a mais antiga (com resumo de contagens por status) e pode filtrar por qualquer status individual ou exibir todos.
2. **Given** uma operação com status `pending` na tela de Operações de Curadoria, **When** o curador clica em **Desfazer** e confirma, **Then** a operação `pending` é removida e o campo correspondente no registro local da aba Horizon é restaurado ao valor anterior.
3. **Given** uma operação com status `sent`, `applied` ou `conflict`, **When** o curador visualiza essa operação na lista, **Then** a ação **Desfazer** não está disponível para ela, pois operações já enviadas ou processadas pelo ETL não podem ser apagadas localmente como pendentes.

---

### Edge Cases

- **Edição em registro sem `horizon_id`**: Se o curador tentar editar um registro da aba Horizon que não possui `horizon_id` (por exemplo, criado manualmente ou ausente em `horizon_ids_canonical.json`), o sistema deve avisar claramente que não é possível registrar operação de curadoria sem `horizon_id` (evitando gravar operação órfã ou inválida).
- **Edições múltiplas no mesmo campo antes do envio**: Se o curador editar o campo `name` de `"A"` para `"B"` (gerando operação `pending`) e depois editar o mesmo campo de `"B"` para `"C"` antes de enviar, o `old_value` deve preservar o valor original do pacote importado (`"A"`), refletindo fielmente o que veio da fonte no ZIP.
- **Desfazer quando houve múltiplas edições no mesmo campo**: Ao desfazer uma operação `pending`, o valor local do campo deve voltar ao valor imediatamente anterior (ou ao valor original do pacote importado quando era a única operação pendente naquele campo).
- **Preservação das operações ao reimportar um ZIP**: A tabela local de operações de curadoria não deve ser apagada quando o curador importa um novo `exports_canonical.zip` (ela é a fonte de verdade das correções do curador e será sincronizada com o relatório na Issue #8).
- **Edição de campo para valor vazio/nulo**: Limpar um campo opcional deve registrar `new_value` como nulo/vazio de forma consistente, distinguindo valor ausente de texto literal `"null"`.
- **Isolamento em relação às demais abas**: A gravação de operações de curadoria e a obrigatoriedade de motivo aplicam-se exclusivamente à aba Horizon v2, sem alterar o comportamento das abas Horizon legado, SRC, Egressos ou Egressos — Dados.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema DEVE manter uma estrutura persistente local dedicada às operações de curadoria da aba Horizon (isolada das tabelas importadas do ZIP, de modo que reimportações não apaguem o histórico de operações), armazenando para cada operação: `op_id` (UUID v4 único), `op` (tipo da operação, nesta entrega `set_field`), `entity_type` (sempre o `entity_type` canônico do `horizon_etl`, incluindo `"person"` para pesquisadores e estudantes), `horizon_id`, `field`, `old_value`, `new_value`, `reason`, `author`, `created_at` (UTC ISO 8601 com sufixo `Z`) e `status`.
- **FR-002**: O campo `status` de uma operação DEVE suportar os valores `pending`, `sent`, `applied` e `conflict` (e preparar extensibilidade para os demais outcomes do relatório da Issue #8), iniciando sempre como `pending` no momento em que o curador grava a edição.
- **FR-003**: Toda edição de campo em um registro existente da aba Horizon DEVE exigir o preenchimento de um motivo (`reason`, texto livre não vazio após remoção de espaços) antes de salvar, recusando edições sem motivo com mensagem clara ao curador.
- **FR-004**: Ao salvar uma edição na aba Horizon com um ou mais campos efetivamente modificados, o sistema DEVE, de forma atômica, atualizar o registro local e gravar (ou consolidar) uma operação `set_field` para cada campo modificado, sem gerar operações quando nenhum campo tiver mudado. Caso já exista uma operação `pending` para o mesmo `(entity_type, horizon_id, field)`, o sistema DEVE consolidar na operação pendente existente preservando o `old_value` original do ZIP e atualizando `new_value`, `reason`, `author` e `created_at` — removendo a operação pendente caso `new_value` volte a ser igual a `old_value`.
- **FR-005**: O campo `old_value` de cada operação `set_field` DEVE refletir o valor original do registro no pacote `exports_canonical.zip` importado (mesmo que o campo seja editado mais de uma vez localmente), para que o `horizon_etl` possa detectar posteriormente se a fonte mudou.
- **FR-006**: O campo `author` DEVE ser preenchido automaticamente com a identificação do usuário local autenticado na sessão atual, e `created_at` DEVE ser gerado automaticamente em UTC no formato ISO 8601 (ex.: `2026-12-09T14:00:00Z`).
- **FR-007**: Quando o campo editado for um campo relacional que referencia outro registro da aba Horizon (`campus`, `research_group`, `organization`), a tela de edição DEVE apresentar um seletor (dropdown) populado com os registros locais da entidade de destino (exibindo nome e `horizon_id`), e o sistema DEVE armazenar em `new_value` (e em `old_value`, quando o vínculo anterior possuir identidade) o `horizon_id` do registro apontado — nunca o nome textual nem o `id` numérico — atualizando também a representação local do vínculo no registro.
- **FR-008**: O sistema DEVE impedir a gravação de operação de curadoria quando o registro editado (ou o registro de destino de um campo relacional) não possuir `horizon_id` associado, exibindo mensagem clara ao curador.
- **FR-009**: A aba Horizon DEVE oferecer uma tela dedicada para listar as operações de curadoria registradas, exibindo `op`, `entity_type`, `horizon_id`, `field`, `old_value`, `new_value`, `reason`, `author`, `created_at` e `status`, com filtro por status (`Todos`, `pending`, `sent`, `applied`, `conflict`) e contadores por status.
- **FR-010**: Na tela de Operações de Curadoria, o curador DEVE poder desfazer qualquer operação com status `pending`; ao desfazer, o sistema DEVE, atomicamente, remover a operação pendente e restaurar o valor do campo no registro local da aba Horizon ao estado anterior. Operações com status diferente de `pending` NÃO podem ser desfeitas por essa ação.
- **FR-011**: As alterações desta especificação NÃO DEVEM afetar o funcionamento das abas Horizon legado, SRC, Egressos ou Egressos — Dados.

### Key Entities *(include if feature involves data)*

- **Operação de Curadoria (`CurationOperation`)**: Registro imutável/auditável de uma correção feita pelo curador sobre um registro do Horizon, contendo `op_id` (UUID), `op` (`set_field`), `entity_type`, `horizon_id`, `field`, `old_value`, `new_value`, `reason`, `author`, `created_at` (UTC ISO 8601) e `status` (`pending` | `sent` | `applied` | `conflict`).
- **Valor Original da Fonte (`old_value`)**: Valor do campo tal como constava no `exports_canonical.zip` importado antes das edições locais do curador, preservado para permitir detecção de conflitos pelo `horizon_etl`.
- **Vínculo Relacional por `horizon_id`**: Representação normalizada de campos que apontam para outra entidade (como `campus` → `campus:vitoria` ou `research_group` → `research_group:...`), substituindo nomes ou `id` numéricos voláteis pela identidade estável.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das edições de campo salvas em registros com `horizon_id` na aba Horizon geram atomicamente a respectiva operação `set_field` com `op_id` UUID válido, `old_value`, `new_value`, `reason`, `author`, `created_at` UTC ISO 8601 e `status = "pending"`.
- **SC-002**: 100% das tentativas de salvar uma edição sem `reason` (vazio ou só espaços) são bloqueadas antes de alterar os dados locais ou gravar operações.
- **SC-003**: 100% das correções em campos relacionais (`campus`, `research_group`, `organization`) gravam o `horizon_id` do registro apontado em `new_value` (0 operações relacionais gravadas com `id` numérico ou nome livre).
- **SC-004**: O curador consegue listar, filtrar por qualquer status (`pending`, `sent`, `applied`, `conflict`) e desfazer uma operação `pending` restaurando o registro local ao valor anterior em 100% dos casos testados, sem permitir desfazer operações já enviadas/aplicadas.
- **SC-005**: Reimportar um `exports_canonical.zip` preserva 100% das operações de curadoria gravadas na tabela local (nenhuma perda de histórico na reimportação) e zero regressões ocorrem nas demais abas do aplicativo.

## Assumptions

- O escopo desta entrega (2/5 — Issue #5) foca exclusivamente nas operações `set_field` na aba **Horizon v2** (as operações `merge` pertencem à Issue #6, o envio de `data/curation/horizon_curations.json` ao GitHub pertence à Issue #7 e a leitura de `curation_report.json` com reaplicação automática pertence à Issue #8).
- O valor de `author` utiliza o identificador (e-mail/username) do administrador autenticado na sessão local atual.
- A tela de Operações de Curadoria será acessível diretamente no menu lateral da aba Horizon (junto às demais páginas da aba Horizon).
