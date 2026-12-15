# Feature Specification: Curadoria para Extensões (SRC) e Egressos-Dados com Envio Apenas do Arquivo de Correções

**Feature Branch**: `054-src-egressos-curation`  
**Created**: 2026-12-15  
**Status**: Draft  
**Input**: Curadoria para extensoes (`src`) e `egressos_dados` enviando apenas o arquivo de correções [Issue #17]: Replicar o fluxo de curadoria do `horizon_v2` (specs 045 a 048 e 052) para os projetos `src` (extensoes) e `egressos_dados`, substituindo o envio dos dados inteiros pelo envio apenas do arquivo de curadoria via nova branch/PR, e tornar o projeto `egressos` (site) somente leitura (sem envio ao GitHub).

## Clarifications

### Session 2026-12-15

- Q: No projeto `egressos_dados`, como o Research Hub deve tratar o desfazimento de uma correção que já foi enviada ao GitHub (`sent`, `applied` ou `conflict`)? → A: Permitir desfazer `pending` localmente na hora e oferecer a ação **"Remover no próximo envio"** (`pending_removal`) para operações já enviadas (`sent`/`applied`/`conflict`), excluindo esses `op_id`s de `data/curadoria.json` no próximo envio (enviando `[]` se ficar vazio).
- Q: Quando e como o Research Hub deve ler e reconciliar o relatório de curadoria (`curadoria_relatorio.json`) para `src` (Extensões) e `egressos_dados`? → A: Reconciliar automaticamente durante o download/importação do GitHub e disponibilizar um botão **"Atualizar relatório"** na tela de Operações de Curadoria de cada projeto (sem erro bloqueante caso o relatório ainda não exista ou esteja offline).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Curadoria baseada em operações `set_field` para o projeto `src` (Extensões) (Priority: P1)

Quando o curador edita uma ação na aba **Extensões (`src`)**, alterações em qualquer um dos 6 campos aceitos pelo repositório `extensoes` (`Campus`, `Coordenador(a)`, `Natureza`, `Tipo ação`, `Grande área conhecimento`, `Área temática principal`) atualizam a visualização local e gravam uma operação `set_field` pendente (`op_id` UUID, `acao_id` em texto numérico, `processo` igual ao `Processo nº`, `old_value` original do SRC nunca usando a categoria `"(inferida)"`, `new_value`, `reason`, `author`, `created_at` UTC ISO 8601). Edições em outros campos da ação atualizam apenas localmente sem travar a fila. Ao enviar ao GitHub, o sistema valida as operações `pending` conforme o contrato do `extensoes` e envia **exclusivamente** `estado/curadoria.json` (`{"format_version": 1, "operations": [...]}`) em nova branch/PR, unindo com o arquivo remoto sem duplicar `op_id` e promovendo as enviadas para `sent`.

**Why this priority**: O repositório `extensoes` raspa o SRC do zero semanalmente; enviar apenas o consolidado inteiro fazia todas as correções desaparecerem na rodada seguinte.

**Independent Test**: Editar `Campus` de uma ação no `src` informando motivo, confirmar que grava 1 operação `pending` com `acao_id` e `processo` corretos; acionar o envio ao GitHub e verificar que o PR/commit altera exclusivamente `estado/curadoria.json` com as chaves exatas e que um segundo envio sem novas edições não duplica operações.

**Acceptance Scenarios**:

1. **Given** uma ação importada no `src` com `id = "108"` e `Processo nº = "23158.000916/2013-02"`, **When** o curador altera `Campus` de `"Vitória"` para `"Serra"` informando motivo, **Then** a base local reflete `"Serra"` e uma operação `pending` é gravada com `acao_id = "108"`, `processo = "23158.000916/2013-02"`, `old_value = "Vitória"`, `new_value = "Serra"`.
2. **Given** uma operação `pending` no `src` com `reason` contendo CPF/e-mail/telefone, campo > 500 caracteres ou `new_value` inexistente no SRC (exceto `Coordenador(a)` com nome e sobrenome válidos), **When** o curador aciona o envio, **Then** a operação inválida é barrada antes de qualquer chamada ao GitHub com motivo claro (e sem bloquear eventuais `pending` válidas).
3. **Given** operações `pending` válidas no `src` e um `estado/curadoria.json` já existente na branch base, **When** o curador envia ao GitHub, **Then** apenas `estado/curadoria.json` é enviado em nova branch unindo as operações sem repetir `op_id`, e as enviadas passam para `sent`.

---

### User Story 2 - Curadoria baseada em operações `set_field` para o projeto `egressos_dados` (Priority: P1)

Quando o curador edita um registro no projeto **Egressos — Dados (`egressos_dados`)**, alterações nos 3 campos aceitos (`cargo_atual`, `empresa_atual`, `local_atual`) atualizam a visualização local e gravam uma operação `set_field` pendente identificada pelo `slug` da pessoa (final do endereço do perfil, nunca o nome), com `op_id` (UUID), `old_value`, `new_value`, `reason`, `author` e `created_at` (UTC ISO 8601). Edições em outros campos ou datasets atualizam apenas localmente sem gerar operação inválida. Ao enviar ao GitHub, o sistema valida as operações `pending` segundo o contrato do `egressos-dados` e envia **exclusivamente** `data/curadoria.json` (`{"format_version": 1, "operations": [...]}` — lista vazia = `[]`, nunca apagando o arquivo) via nova branch/PR, unindo com o remoto sem duplicar `op_id`.

**Why this priority**: O repositório `egressos-dados` regera seus 39 arquivos a cada execução e seu CI reprova PRs que alterem arquivos além de `data/curadoria.json` ou contenham operações `invalid`.

**Independent Test**: Editar `empresa_atual` de um egresso em `egressos_dados` informando motivo, confirmar gravação da operação `pending` identificada por `slug`; acionar o envio e verificar que o commit/PR altera apenas `data/curadoria.json`, barras valores proibidos (e-mail, telefone, dinheiro, `<`, `>`, cor hex, nome completo do cadastro, >160 chars) antes de qualquer chamada ao GitHub.

**Acceptance Scenarios**:

1. **Given** um egresso em `egressos_dados` com perfil `.../pessoa-inventada-exemplo`, **When** o curador altera `cargo_atual` informando motivo, **Then** o registro local atualiza e uma operação `pending` é gravada com `slug = "pessoa-inventada-exemplo"`.
2. **Given** uma operação `pending` em `egressos_dados` com `new_value` contendo e-mail, telefone, valor monetário, `<`, `>`, código de cor (`#A1B2C3`), caractere invisível, >160 caracteres, mais de uma linha ou nome completo de pessoa presente no cadastro, **When** o envio é acionado, **Then** a operação é bloqueada localmente com o motivo antes de qualquer chamada ao GitHub.
3. **Given** uma correção `pending` ou `sent` em `egressos_dados` que o curador desfaz, **When** o próximo envio ocorre, **Then** a operação removida não figura mais em `data/curadoria.json` (se nenhuma restar, envia `{"format_version": 1, "operations": []}`).

---

### User Story 3 - Tornar o projeto `egressos` (site) somente leitura (Priority: P1)

A pasta `dados/` do projeto `egressos` (site) é gerada automaticamente pelo `egressos-dados`. Para evitar perda de trabalho, o projeto `egressos` passa a ser **somente leitura**: o curador pode baixar e visualizar os dados normalmente, mas o envio ao GitHub é bloqueado tanto na interface quanto no núcleo da aplicação, orientando o usuário a enviar correções pelo projeto `egressos_dados`.

**Why this priority**: Impede que edições feitas diretamente na aba do site sejam sobrescritas na publicação seguinte do pipeline.

**Independent Test**: Abrir a sincronização do projeto `egressos` e confirmar ausência de controles de envio ao GitHub e exibição da orientação para `egressos_dados`; acionar o comando de envio para `egressos` no backend e confirmar bloqueio explícito.

**Acceptance Scenarios**:

1. **Given** o painel de sincronização do projeto `egressos`, **When** renderizado ao usuário, **Then** apenas a opção de baixar/importar está disponível para envio zero, exibindo aviso de modo somente leitura indicando `egressos_dados`.
2. **Given** uma tentativa direta de envio ao GitHub para `egressos`, **When** validada pelo núcleo, **Then** é recusada antes de qualquer chamada de rede.

---

### User Story 4 - Reconciliação de relatórios e tela de operações para `src` e `egressos_dados` (Priority: P2)

Após a rodada de processamento de cada repositório de destino, ao importar/sincronizar novamente ou consultar o relatório (`https://ifesserra-lab.github.io/extensoes/api/curadoria_relatorio.json` para `src`; `data/curadoria_relatorio.json` no repositório `egressos-dados` para `egressos_dados`), o sistema atualiza o status de cada operação pelo `op_id` (`applied`, `already_matched`, `conflict` exibindo `source_value` e mantendo a correção ativa, `superseded` no `src`, `invalid` exibindo `reason`, `missing_record`), reaplica as operações abertas (`pending`, `sent`, `conflict`) sobre a base recém-importada e disponibiliza tela de Operações de Curadoria com filtro por status e ações de desfazer (`pending`) ou descartar (`invalid`).

**Why this priority**: Fecha o ciclo de feedback para que o curador acompanhe se suas correções foram aplicadas, conflitaram ou foram rejeitadas, mantendo a visualização local consistente.

**Independent Test**: Importar dados acompanhados de `curadoria_relatorio.json` (via resposta mockada para `src` ou arquivo remoto/local para `egressos_dados`), confirmar atualização de todos os status, reaplicação das operações abertas na base local e funcionamento dos filtros/ações de desfazer e descartar na tela de operações.

**Acceptance Scenarios**:

1. **Given** operações `sent` em `src` ou `egressos_dados`, **When** o relatório correspondente retorna `applied`, `already_matched`, `conflict` (com `source_value`), `invalid` (com `reason`), `missing_record` ou `superseded`, **Then** os status locais são atualizados e operações `pending`/`sent`/`conflict` são reaplicadas na base importada.
2. **Given** a tela de operações de curadoria do projeto (`src` ou `egressos_dados`), **When** o curador filtra por status ou clica em Desfazer (`pending`) / Descartar (`invalid`), **Then** a fila local é atualizada de forma consistente.

---

### Edge Cases

- **Segundo envio sem novas edições:** Se todas as operações já estão `sent` e nenhuma `pending` nova existe (exceto remoção explícita em `egressos_dados` caso suportado), o envio sem pendências é bloqueado localmente sem criar PR vazio/duplicado.
- **Categoria `"(inferida)"` no SRC (`src`):** Quando `old_value` original era nulo/vazio ou marcado com `(inferida)`, o valor gravado em `old_value` nunca pode conter `"(inferida)"` (usa o valor bruto do SRC ou `null`/`""`).
- **Desfazimento em `egressos_dados` após envio (`sent`):** Como o contrato do `egressos-dados` determina que desfazer uma correção significa retirá-la da lista de `data/curadoria.json`, permitir remoção/sincronização garantindo que `data/curadoria.json` nunca seja apagado (`operations: []`).
- **Edições mistas ou fora dos campos aceitos:** Alterações em campos fora da lista aceita (`src`: fora dos 6 campos; `egressos_dados`: fora dos 3 campos) atualizam apenas localmente sem exigir motivo e sem gravar operação inválida.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (`src` — Gravação de operações):** Edições no `src` MUST gravar operações `set_field` (`pending`) apenas para os 6 campos aceitos (`Campus`, `Coordenador(a)`, `Natureza`, `Tipo ação`, `Grande área conhecimento`, `Área temática principal`), identificadas por `acao_id` (só dígitos, até 7) e `processo` (`Processo nº`), preservando `old_value` bruto do SRC (nunca `"(inferida)"`); outros campos atualizam apenas localmente sem exigir motivo.
- **FR-002 (`src` — Validação pré-envio):** Antes de enviar `estado/curadoria.json`, o sistema MUST validar operações `pending` verificando: chaves exatas obrigatórias sem extras (`op_id`, `op`, `acao_id`, `processo`, `field`, `old_value`, `new_value`, `reason`, `author`, `created_at`), limite de 500 caracteres em todo texto, `acao_id` só dígitos (até 7), `processo` igual ao `Processo nº`, `new_value` existente no SRC para o campo (ou nome e sobrenome válido com apenas letras, espaço, `.`, `'` e `-` em `Coordenador(a)`), e ausência de CPF/e-mail/telefone em `reason`/`author`.
- **FR-003 (`src` — Envio apenas do arquivo de curadoria):** O envio do `src` ao GitHub MUST publicar exclusivamente `estado/curadoria.json` (`{"format_version": 1, "operations": [...]}`) via nova branch/PR, unindo com o arquivo remoto sem duplicar `op_id` e promovendo apenas as enviadas para `sent`.
- **FR-004 (`egressos_dados` — Gravação de operações):** Edições em `egressos_dados` MUST gravar operações `set_field` (`pending`) apenas para os 3 campos aceitos (`cargo_atual`, `empresa_atual`, `local_atual`), identificadas por `slug` (final do endereço do perfil, nunca o nome); outros campos/datasets atualizam apenas localmente sem exigir motivo.
- **FR-005 (`egressos_dados` — Validação pré-envio):** Antes de enviar `data/curadoria.json`, o sistema MUST validar operações `pending` verificando: `op_id` UUID único, `op == "set_field"`, `slug` válido sem espaços, `field` nos 3 aceitos, `old_value` texto ou `null`, `new_value` entre 1 e 160 caracteres em linha única sem caractere de controle/invisível, sem e-mail, telefone, valor monetário, `<`, `>`, código de cor (`#RGB`/`#RRGGBB`) nem nome completo de alguém presente no cadastro de egressos, e `reason`/`author`/`created_at` válidos sem CPF/e-mail/telefone.
- **FR-006 (`egressos_dados` — Envio apenas do arquivo de curadoria):** O envio de `egressos_dados` ao GitHub MUST publicar exclusivamente `data/curadoria.json` (`{"format_version": 1, "operations": [...]}` — lista vazia = `[]`, nunca apagando o arquivo) via nova branch/PR, unindo com o remoto sem duplicar `op_id`, excluindo da lista operações marcadas como `pending_removal` (e removendo-as localmente após o envio) e promovendo as enviadas para `sent`.
- **FR-007 (Não bloqueio e validação apenas de `pending`):** Tanto no `src` quanto no `egressos_dados`, apenas operações `pending` são validadas no envio; operações históricas (`sent`, `applied`, `already_matched`, `conflict`, `superseded`, `invalid`, `missing_record`) nunca travam o envio, e operações `pending` válidas são enviadas mesmo se existirem `pending` inválidas (que ficam retidas e listadas ao usuário).
- **FR-008 (`egressos` somente leitura):** O projeto `egressos` (site) MUST bloquear qualquer envio ao GitHub no núcleo e na UI, mantendo download e visualização com aviso orientando para `egressos_dados`.
- **FR-009 (Reconciliação de relatórios e reaplicação):** O sistema MUST ler/reconciliar `https://ifesserra-lab.github.io/extensoes/api/curadoria_relatorio.json` (para `src`) e `data/curadoria_relatorio.json` (para `egressos_dados`) casando por `op_id` tanto automaticamente durante o download/importação do GitHub quanto sob demanda via ação dedicada (sem erro bloqueante se ausente/offline), atualizar status/motivos/`source_value` e reaplicar operações abertas (`pending`, `sent`, `conflict`) sobre os dados recém-importados.
- **FR-010 (Tela de Operações de Curadoria):** O sistema MUST oferecer visualização das operações de curadoria de `src` e `egressos_dados` com filtro por status, contadores, `source_value` em conflitos, `reason` em inválidas, desfazer (`pending`), descartar (`invalid`), **"Remover no próximo envio"** (`sent`/`applied`/`conflict` no `egressos_dados`) e botão **"Atualizar relatório"**.

### Key Entities *(include if feature involves data)*

- **Operação de Curadoria (`src` / `egressos_dados`)**: Registro local versionado por `op_id` (UUID), projeto (`src` ou `egressos_dados`), chave de identidade (`acao_id` + `processo` no `src`; `slug` no `egressos_dados`), `field`, `old_value`, `new_value`, `reason`, `author`, `created_at`, `status` e campos de relatório (`report_outcome`, `report_reason`, `report_source_value`).

## Assumptions

- O `src` mantém os valores brutos do SRC importado e a lista de valores existentes por campo na base local para validação de `new_value`.
- No `egressos_dados`, os nomes completos de todas as pessoas do cadastro importado estão disponíveis na tabela local de egressos para a checagem `new_value_nome`.
- O caminho padrão configurado no GitHub para envio de curadoria passa a ser `estado/curadoria.json` (`src`) e `data/curadoria.json` (`egressos_dados`).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% dos envios do `src` alteram exclusivamente `estado/curadoria.json` e 100% dos envios do `egressos_dados` alteram exclusivamente `data/curadoria.json` (nunca enviando os datasets inteiros).
- **SC-002**: 100% das operações fora do contrato de cada repositório (LGPD, limites de tamanho, campos não aceitos, nomes no `egressos_dados`, valores inexistentes no `src`) são barradas antes de qualquer chamada HTTP ao GitHub.
- **SC-003**: 0% dos envios repetidos sem novas alterações duplicam `op_id` nos arquivos remotos.
- **SC-004**: 100% das tentativas de envio pelo projeto `egressos` (site) são bloqueadas, mantendo 100% do fluxo de download/visualização funcional.
- **SC-005**: 100% dos resultados de `curadoria_relatorio.json` (6 outcomes no `src` e 5 no `egressos_dados`) são reconciliados por `op_id` e refletidos na tela de operações e na reaplicação local.
