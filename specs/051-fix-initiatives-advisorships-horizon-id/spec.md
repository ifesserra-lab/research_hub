# Feature Specification: Correção de Mapeamento de `horizon_id` em `initiatives` e `advisorships`

**Feature Branch**: `051-fix-initiatives-advisorships-horizon-id`  
**Created**: 2026-12-10  
**Status**: Draft  
**Input**: Corrigir mapeamento de `horizon_id` em `initiatives` e `advisorships` na importação do Horizon [Issue #14]: Na importação do `exports_canonical.zip` (aba Horizon), corrigir a busca no `horizon_ids_canonical.json`: para `hv2_initiatives` procurar primeiro como `entity_type` `"initiative"` e, se não encontrar, como `"advisorship"`; para `hv2_advisorships` procurar como `"initiative"`. Armazenar o `entity_type` real do `horizon_id` encontrado (ou derivá-lo do prefixo do `horizon_id`) para que operações de curadoria usem o `entity_type` real e não o da tabela. Como o `horizon_etl` (spec 046) ainda não aceita operações em `advisorship`, impedir a gravação de operação de curadoria (ou avisar na interface) quando o registro tiver `horizon_id` do tipo `advisorship`, mantendo o relatório de linhas sem `horizon_id` para eventuais ausências reais.

## Clarifications

### Session 2026-12-10

- Q: Quando o curador abrir e salvar uma edição em um registro cujo `horizon_id` é do tipo `advisorship:...`, qual deve ser o comportamento? → A: Salvar a edição apenas localmente (sem exigir `reason` nem gravar operação em `hv2_curation_operations`) e exibir aviso explícito na tela de detalhe de que orientações (`advisorship`) não são enviadas ao Horizon ETL.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Associar `horizon_id` corretamente para `initiatives` e `advisorships` na importação (Priority: P1)

Ao importar o pacote `exports_canonical.zip` na aba Horizon, o sistema consulta o catálogo `horizon_ids_canonical.json` respeitando a composição real das tabelas do `horizon_etl`: para registros de iniciativas (`initiatives`), procura primeiro com tipo `"initiative"` e, caso não encontre, procura com tipo `"advisorship"` (orientações e bolsas armazenadas na mesma tabela); para registros da tabela de orientações por projeto (`advisorships`), procura com tipo `"initiative"`. Somente registros realmente ausentes do catálogo passam a constar no aviso de linhas sem `horizon_id`.

**Why this priority**: Corrige o falso aviso de 12.199 linhas sem `horizon_id` (12.009 em `initiatives` e 190 em `advisorships`), tornando o relatório pós-importação preciso e útil.

**Independent Test**: Importar um `exports_canonical.zip` contendo projetos e orientações em `initiatives`, linhas em `advisorships`, e um `horizon_ids_canonical.json` onde orientações têm `entity_type = "advisorship"` e linhas de `advisorships` têm `entity_type = "initiative"`. Confirmar que todas recebem o `horizon_id` correspondente e que apenas uma linha genuinamente ausente do catálogo aparece no aviso de linhas sem `horizon_id`.

**Acceptance Scenarios**:

1. **Given** `initiatives` contém um projeto (`id = 3521`) cadastrado no catálogo como `initiative` e uma orientação (`id = 5016`) cadastrada no catálogo como `advisorship`, **When** o `exports_canonical.zip` é importado na aba Horizon, **Then** o projeto recebe `initiative:...` e a orientação recebe `advisorship:...` como `horizon_id`.
2. **Given** `advisorships` contém uma linha (`id = 99`) cujo projeto correspondente está cadastrado no catálogo como `initiative`, **When** o `exports_canonical.zip` é importado, **Then** essa linha recebe `initiative:...` como `horizon_id`.
3. **Given** uma linha de `advisorships` ou `initiatives` realmente não existe no catálogo `horizon_ids_canonical.json`, **When** o `exports_canonical.zip` é importado, **Then** ela continua sendo contabilizada e exibida no relatório de registros sem `horizon_id`.

---

### User Story 2 - Registrar operações de curadoria com o `entity_type` real do `horizon_id` (Priority: P1)

Ao editar um campo de um projeto exibido em `initiatives` ou `advisorships`, o sistema determina o `entity_type` da operação de curadoria a partir do tipo real do `horizon_id` do registro (derivado do prefixo do `horizon_id` ou do catálogo), em vez de assumir cegamente o tipo padrão da tabela, permitindo que edições em projetos presentes em `advisorships` ou `initiatives` gerem operações válidas (`entity_type = "initiative"`) aceitas pelo `horizon_etl`.

**Why this priority**: Garante que correções em projetos listados na tela de orientações (`advisorships`) sejam gravadas com `entity_type = "initiative"` e aplicadas normalmente pelo ETL, em vez de serem rejeitadas.

**Independent Test**: Editar `status` ou `campus` de um registro em `advisorships` que possui `horizon_id` `initiative:sigpesq-pj:3521` e verificar que a operação gravada possui `entity_type = "initiative"`, é aceita na validação de envio e mantém busca/resolução por `horizon_id` funcionando corretamente.

**Acceptance Scenarios**:

1. **Given** um registro em `advisorships` com `horizon_id = "initiative:sigpesq-pj:3521"`, **When** o curador altera seu `campus` ou `status` informando o motivo, **Then** a operação gravada usa `entity_type = "initiative"`.

---

### User Story 3 - Proteger contra operações em `advisorship` enquanto o `horizon_etl` não as aceita (Priority: P2)

Quando o registro editado possui `horizon_id` do tipo `advisorship` (ex.: `advisorship:sigpesq-pt:5016-2210`), o sistema não grava operação de curadoria inválida para envio ao `horizon_etl` (já que a spec 046 aceita apenas `initiative.campus` e `initiative.status`) e informa claramente na interface que orientações ainda não possuem suporte de curadoria no Horizon, mantendo a edição local opcional ou orientação explícita ao curador sem nunca travar a fila de envio.

**Why this priority**: Evita que o curador acumule operações `advisorship` condenadas a falhar na validação ou voltar como `invalid` do ETL.

**Independent Test**: Abrir ou editar na aba Horizon um registro com `horizon_id` `advisorship:...` e confirmar que nenhuma operação de curadoria é gravada na fila de envio (ou que a edição é bloqueada/avisada como não suportada pelo Horizon ETL), mantendo todas as demais operações válidas desbloqueadas.

**Acceptance Scenarios**:

1. **Given** uma linha em `initiatives` com `horizon_id = "advisorship:sigpesq-pt:5016-2210"`, **When** o curador visualiza ou salva uma edição nessa linha, **Then** a interface avisa claramente que registros do tipo `advisorship` ainda não são sincronizados com o Horizon e nenhuma operação inválida é gravada na fila de envio.

---

### Edge Cases

- **Colisão impossível entre `initiative` e `advisorship` em `initiatives`:** Como ambos compartilham a mesma tabela de origem no `horizon_etl`, a busca em `initiatives` testa `("initiative", id)` primeiro e só faz fallback para `("advisorship", id)` se o primeiro não existir.
- **Formato de `horizon_id` sem prefixo reconhecido:** Caso um `horizon_id` futuro não comece com um prefixo conhecido, o fallback seguro usa o `entity_type` padrão da tabela.
- **Busca e resolução por `horizon_id` (`hv2_get_by_horizon_id`):** Registros em `hv2_initiatives` com prefixo `advisorship:...` e em `hv2_advisorships` com prefixo `initiative:...` continuam localizáveis pela busca por `horizon_id` (incluindo fallback entre `hv2_initiatives` e `hv2_advisorships` quando `entity_type` for `initiative` ou `advisorship`).
- **Demais entidades (`researchers`, `students`, `organizations`, `groups`, `campuses`):** Permanecem 100% inalteradas.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Na importação de `exports_canonical.zip` na aba Horizon, ao associar `horizon_id` para a tabela `hv2_initiatives`, o sistema MUST consultar o catálogo primeiro com `entity_type = "initiative"` e, se não encontrar, com `entity_type = "advisorship"`.
- **FR-002**: Na importação de `exports_canonical.zip` na aba Horizon, ao associar `horizon_id` para a tabela `hv2_advisorships`, o sistema MUST consultar o catálogo com `entity_type = "initiative"`.
- **FR-003**: O relatório de linhas sem `horizon_id` MUST contabilizar apenas os registros que continuarem sem correspondência após aplicar as regras FR-001 e FR-002.
- **FR-004**: Ao registrar operações de curadoria ou resolver registros por `horizon_id`, o sistema MUST determinar o `entity_type` real a partir do `horizon_id` do registro (ex.: `initiative:...` → `"initiative"`, `advisorship:...` → `"advisorship"`), em vez de assumir apenas o tipo estático da tabela.
- **FR-005**: Quando o registro editado possuir `horizon_id` do tipo `advisorship`, o sistema MUST salvar a alteração apenas na base local (sem exigir `reason` e sem gravar operação em `hv2_curation_operations`) e exibir aviso claro na tela de detalhe informando que correções em `advisorship` ainda não são enviadas ao `horizon_etl`.
- **FR-006**: A busca e resolução de registros por `horizon_id` MUST continuar encontrando registros independentemente de estarem em `hv2_initiatives` ou `hv2_advisorships` quando o `horizon_id` for do tipo `initiative` ou `advisorship`.

### Key Entities *(include if feature involves data)*

- **Iniciativa / Orientação (`hv2_initiatives`, `hv2_advisorships`)**: Tabelas locais do Horizon que podem conter tanto projetos (`initiative:...`) quanto orientações/bolsas (`advisorship:...`).
- **Tipo Real da Entidade (`entity_type` derivado de `horizon_id`)**: Identificador semântico do registro no catálogo canônico (`initiative` vs `advisorship`), determinante para elegibilidade e formato das operações de curadoria.

## Assumptions

- Todos os `horizon_id` emitidos pelo `horizon_etl` seguem o padrão `<entity_type>:<origem>:<id>` (ex.: `initiative:sigpesq-pj:3521`, `advisorship:sigpesq-pt:5016-2210`).
- Não é necessária nova migração SQLite para armazenar o `entity_type`, pois ele é determinístico a partir do prefixo do próprio `horizon_id` gravado na linha (com fallback para o `entity_type` da tabela caso necessário).
- Quando o `horizon_etl` passar a suportar operações em `advisorship` no futuro (TD-067), bastará atualizar a allowlist aceita sem refatorar a estrutura de identidade.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Na importação de um `exports_canonical.zip` representativo do `horizon_etl`, 100% das orientações em `initiatives` com entrada `advisorship` no catálogo e 100% das linhas em `advisorships` com entrada `initiative` no catálogo recebem seu `horizon_id` (eliminando os 12.199 falsos negativos).
- **SC-002**: 100% das edições em projetos (`initiative:...`), seja em `hv2_initiatives` ou `hv2_advisorships`, gravam operações com `entity_type = "initiative"` válidas para envio ao `horizon_etl`.
- **SC-003**: 0 operações com `entity_type = "advisorship"` são gravadas na fila de envio de curadoria, e a interface exibe aviso explícito ao curador nesses registros.
- **SC-004**: Somente registros genuinamente ausentes do `horizon_ids_canonical.json` aparecem no banner de aviso de linhas sem `horizon_id`.
