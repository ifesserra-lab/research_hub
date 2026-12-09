# Feature Specification: Fusão de Duplicatas como Operação `merge` por `horizon_id`

**Feature Branch**: `046-curation-merge-operation`  
**Created**: 2026-12-09  
**Status**: Draft  
**Input**: User description: "Curadoria como fonte de verdade (3/5) [Issue #6]: Ao fundir registros duplicados na aba Horizon, gravar uma operação merge na tabela de curadoria contendo op_id, entity_type, keep_horizon_id (registro que permanece), merged_horizon_ids (lista dos registros absorvidos), reason, author, created_at e status. Continuar aplicando a fusão na base local para o curador visualizar o resultado, sem alterar horizon_ids_canonical.json nem horizon_id_aliases_canonical.json (a criação de aliases fica sob responsabilidade do horizon_etl)."

## Clarifications

### Session 2026-12-09

- Q: Na tela de Operações de Curadoria, como deve funcionar o cancelamento/desfazer de uma operação `merge` que ainda está `pending` (antes de ser enviada ao GitHub)? (FR-006) → A: Permitir cancelar/remover a operação `merge` `pending` da fila de curadoria (evitando o envio ao ETL), exibindo aviso claro de que os registros locais só reaparecem ao reimportar o ZIP.
- Q: Quais entidades da aba Horizon devem permitir registrar operações `merge` na tabela de curadoria? (FR-001) → A: Permitir `merge` na aba Horizon v2 apenas para `person` (Pesquisadores/Estudantes), `organization` e `research_group` (alinhado à spec 046 do `horizon_etl`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Gravar operação `merge` com `horizon_id` ao fundir duplicatas na aba Horizon (Priority: P1)

Um curador autenticado identifica registros duplicados na aba Horizon (por exemplo, dois registros do mesmo pesquisador, organização ou grupo de pesquisa) e aciona a fusão escolhendo qual registro permanecerá (`keep`) e quais registros duplicados serão absorvidos (`merged`), informando o motivo obrigatório (`reason`). O sistema continua aplicando a fusão na base local para que o curador veja o resultado unificado imediatamente e, na mesma operação atômica, grava uma operação `merge` no histórico local de curadoria contendo `op_id` (UUID), `op = "merge"`, `entity_type` canônico (ex.: `person`, `organization`, `research_group`), `keep_horizon_id` (identidade estável do registro que permanece), `merged_horizon_ids` (lista das identidades estáveis absorvidas), `reason`, `author` (usuário autenticado), `created_at` (UTC ISO 8601) e `status = "pending"`.

**Why this priority**: Esta é a entrega central da Issue #6. Hoje a fusão apaga duplicados apenas localmente, deixando seus `horizon_id` órfãos. Ao registrar a operação `merge` por `horizon_id`, o `horizon_etl` poderá absorver os duplicados de forma reproduzível em todas as rodadas futuras e criar os aliases oficiais.

**Independent Test**: Fundir os registros A (que permanece, `horizon_id = A`) e B (absorvido, `horizon_id = B`) na aba Horizon informando um motivo válido; confirmar que B foi fundido em A na base local e que uma operação `merge` com `keep_horizon_id = A`, `merged_horizon_ids = [B]`, `entity_type`, `reason`, `author`, `created_at` UTC e `status = "pending"` foi gravada no histórico de curadoria.

**Acceptance Scenarios**:

1. **Given** dois registros duplicados A (`keep_horizon_id`) e B (`merged_horizon_id`) com `horizon_id` preenchido na aba Horizon, **When** o curador funde B em A informando o motivo `"Mesmo pesquisador com cadastro duplicado no SigPesq"`, **Then** a fusão é aplicada localmente (A absorve os vínculos/dados de B e B deixa de aparecer na listagem local) e é gravada uma operação `merge` com `keep_horizon_id = A`, `merged_horizon_ids = [B]`, `reason`, `author`, `created_at` UTC ISO 8601 e `status = "pending"`.
2. **Given** três registros duplicados A (mantido), B e C (absorvidos), **When** o curador funde B e C em A em uma única operação de fusão com motivo válido, **Then** é gravada uma operação `merge` com `keep_horizon_id = A` e `merged_horizon_ids = [B, C]` (sem duplicatas na lista).
3. **Given** que o curador tenta confirmar uma fusão na aba Horizon sem informar motivo (`reason` vazio ou apenas espaços), **When** aciona confirmar fusão, **Then** o sistema bloqueia a fusão e exibe mensagem clara informando que o motivo é obrigatório, sem alterar a base local nem gravar operação.

---

### User Story 2 - Proteger arquivos de identidade/aliases e validar integridade da fusão (Priority: P2)

O contrato do ecossistema Horizon exige que todo `horizon_id` já publicado continue resolvível (como alias do registro mantido) ou seja aposentado formalmente pelo `horizon_etl`. Por isso, ao fundir registros na aba Horizon, o ResearchHub nunca deve modificar `horizon_ids_canonical.json` nem `horizon_id_aliases_canonical.json` (essa responsabilidade pertence exclusivamente ao `horizon_etl`), e deve recusar qualquer fusão em que o registro mantido ou algum registro absorvido não possua `horizon_id` associado.

**Why this priority**: Impede a criação de operações `merge` inválidas ou corrupção dos arquivos de catálogo/aliases de identidade que seriam rejeitados pelo `horizon_etl`.

**Independent Test**: Tentar fundir registros quando o registro mantido ou um dos duplicados não possui `horizon_id` e confirmar que a operação é recusada antes de qualquer alteração local; após uma fusão válida, confirmar que `horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json` do pacote original permanecem 100% intactos.

**Acceptance Scenarios**:

1. **Given** uma fusão concluída na aba Horizon, **When** os arquivos de identidade do pacote original (`horizon_ids_canonical.json` e `horizon_id_aliases_canonical.json`) são inspecionados (ou preservados numa exportação), **Then** ambos permanecem byte a byte inalterados pelo ResearchHub.
2. **Given** que o registro escolhido para permanecer (ou qualquer um dos registros a absorver) não possui `horizon_id` associado, **When** o curador tenta executar a fusão na aba Horizon, **Then** o sistema recusa a fusão antes de modificar a base local e exibe mensagem clara indicando qual registro está sem `horizon_id`.
3. **Given** uma tentativa de fusão sem registros absorvidos ou onde o `keep_horizon_id` coincide com um dos `merged_horizon_ids`, **When** a fusão é solicitada, **Then** o sistema rejeita a operação com erro de validação sem alterar a base local.

---

### User Story 3 - Visualizar operações `merge` na tela de Operações de Curadoria (Priority: P2)

Na tela de **Operações de Curadoria** da aba Horizon (criada na Issue #5), o curador precisa enxergar tanto as operações `set_field` quanto as operações `merge` registradas, com visualização clara de qual `horizon_id` permaneceu (`keep_horizon_id`), quais `horizon_id` foram absorvidos (`merged_horizon_ids`), o motivo, o autor, a data/hora UTC e o status, respeitando os mesmos filtros por status (`Todas`, `Pendentes`, `Enviadas`, `Aplicadas`, `Conflitos`).

**Why this priority**: Permite ao curador auditar todas as correções — edições de campo e fusões — em um único painel antes de enviá-las ao `horizon_etl` (Issue #7).

**Independent Test**: Executar uma fusão de duplicatas na aba Horizon, abrir a tela de Operações de Curadoria, verificar que a operação `merge` aparece listada com `keep_horizon_id`, lista `merged_horizon_ids`, motivo, autor, data e badge `pending`, e confirmar o funcionamento dos filtros por status.

**Acceptance Scenarios**:

1. **Given** uma operação `merge` gravada com `keep_horizon_id = "person:lattes:10"` e `merged_horizon_ids = ["person:lattes:20"]`, **When** o curador abre a tela de Operações de Curadoria, **Then** a linha identifica claramente o tipo `merge`, o registro mantido (`keep_horizon_id`), os registros absorvidos (`merged_horizon_ids`), motivo, autor, data UTC e status `pending`.
2. **Given** operações `set_field` e `merge` no histórico com diferentes status, **When** o curador filtra por status `pending` (ou `sent`/`applied`/`conflict`), **Then** ambos os tipos de operação respeitam o filtro e são contabilizados nos contadores por status.

---

### Edge Cases

- **Fusão encadeada na mesma sessão (`B` absorvido em `A`, depois `C` absorvido em `A`)**: Cada fusão gera sua operação `merge` (ou mantém `keep_horizon_id = A` com os absorvidos registrados corretamente), sem perder nenhum `merged_horizon_id` já absorvido.
- **Operação `merge` pendente e ação Desfazer**: Diferente de `set_field` (que restaura uma única coluna), uma fusão local apaga registros absorvidos e reescreve vínculos em múltiplas tabelas; o comportamento de Desfazer para `merge` (se permitido via cancelamento/restauração ou apenas exibindo orientação clara até a próxima reimportação) deve ser consistente e nunca deixar a base em estado corrompido.
- **Registros de Pesquisadores e Estudantes**: Assim como em `set_field`, fusões em Pesquisadores e Estudantes devem gravar `entity_type = "person"` (alinhado ao contrato do `horizon_etl`).
- **Isolamento das demais abas**: A fusão na aba Horizon legado (quando existente) não deve gravar operações na tabela de curadoria do Horizon v2 nem exigir o fluxo de curadoria do Horizon v2.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Ao executar uma fusão de registros duplicados na aba Horizon, o sistema DEVE continuar aplicando a fusão na base local (absorvendo os registros duplicados no registro mantido para visualização imediata do curador) e, de forma atômica, gravar uma operação `merge` no histórico local de curadoria.
- **FR-002**: Cada operação `merge` gravada DEVE conter: `op_id` (UUID v4 único), `op = "merge"`, `entity_type` (sempre o `entity_type` canônico do `horizon_etl`, como `"person"`, `"organization"`, `"research_group"`), `keep_horizon_id` (o `horizon_id` do registro mantido), `merged_horizon_ids` (lista não vazia e sem duplicatas dos `horizon_id` absorvidos), `reason` (motivo livre obrigatório), `author` (usuário local autenticado na sessão), `created_at` (UTC ISO 8601 com sufixo `Z`) e `status` inicial `"pending"`.
- **FR-003**: A interface de fusão na aba Horizon DEVE exigir o preenchimento do motivo (`reason`, não vazio após remoção de espaços) antes de confirmar a fusão, bloqueando o envio sem motivo com mensagem clara ao curador.
- **FR-004**: O sistema DEVE validar antes de executar a fusão local que: (a) o `entity_type` da entidade pertence à lista aceita pelo `horizon_etl` para fusão (`person`, `organization` ou `research_group`), (b) `reason` não está vazio, (c) existe ao menos um registro absorvido, (d) o registro mantido e todos os registros absorvidos possuem `horizon_id` não vazio, e (e) `keep_horizon_id` não aparece em `merged_horizon_ids`. Qualquer violação DEVE abortar a fusão sem modificar a base local nem gravar operação.
- **FR-005**: A fusão de duplicados NÃO DEVE alterar `horizon_ids_canonical.json` nem `horizon_id_aliases_canonical.json` (a criação de aliases permanece responsabilidade exclusiva do `horizon_etl`).
- **FR-006**: A listagem de operações de curadoria e a tela **Operações de Curadoria** na aba Horizon DEVEM exibir operações `merge` junto com operações `set_field`, apresentando claramente `keep_horizon_id` e a lista `merged_horizon_ids`, incluí-las nos filtros e contadores por status, e permitir cancelar/remover operações `merge` com status `pending` da fila (com aviso claro na confirmação de que os registros locais absorvidos só reaparecerão ao reimportar o ZIP). Operações `merge` já enviadas ou processadas (`status != pending`) NÃO podem ser canceladas.
- **FR-007**: O fluxo de fusão na aba Horizon legado e nos demais programas do aplicativo NÃO DEVE ser alterado.

### Key Entities *(include if feature involves data)*

- **Operação de Fusão (`merge`)**: Registro de curadoria representando a unificação de um ou mais registros duplicados (`merged_horizon_ids`) em um registro sobrevivente (`keep_horizon_id`), contendo `op_id`, `entity_type`, `keep_horizon_id`, `merged_horizon_ids`, `reason`, `author`, `created_at` e `status`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das fusões válidas realizadas na aba Horizon atualizam a base local e gravam atomicamente a operação `merge` correspondente com `keep_horizon_id`, `merged_horizon_ids`, `entity_type` canônico, `reason`, `author`, `created_at` UTC ISO 8601 e `status = "pending"`.
- **SC-002**: 100% das tentativas de fusão sem motivo ou envolvendo qualquer registro sem `horizon_id` são bloqueadas antes de alterar a base local (0 fusões órfãs ou sem motivo).
- **SC-003**: 0 alterações são feitas em `horizon_ids_canonical.json` ou `horizon_id_aliases_canonical.json` após fusões locais.
- **SC-004**: 100% das operações `merge` gravadas aparecem corretamente na tela de Operações de Curadoria com `keep_horizon_id`, `merged_horizon_ids` e filtros/contadores por status funcionais.

## Assumptions

- O escopo desta entrega (3/5 — Issue #6) cobre o registro, cancelamento `pending` e exibição das operações `merge` na aba **Horizon v2** (restrito a `person`, `organization` e `research_group`, conforme spec 046 do `horizon_etl`), reutilizando a tabela local de operações de curadoria criada na Issue #5.
- A criação oficial de aliases (`horizon_id_aliases_canonical.json`) ocorre exclusivamente no `horizon_etl` quando o arquivo de curadoria for processado.
