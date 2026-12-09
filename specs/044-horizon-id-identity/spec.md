# Feature Specification: Identidade Estável por `horizon_id` nos Registros do Horizon

**Feature Branch**: `044-horizon-id-identity`  
**Created**: 2026-12-09  
**Status**: Draft  
**Input**: User description: "Curadoria como fonte de verdade (1/5) [Issue #4]: Na importação do exports_canonical.zip (aba Horizon, tabelas hv2_*), ler o horizon_ids_canonical.json e gravar o horizon_id de cada linha ligando pelo par (entity_type, id). Exibir o horizon_id na tela de detalhe e permitir buscar por ele. Listar eventuais linhas importadas das 15 tabelas que ficarem sem horizon_id. Preparar a identidade dos registros para que todas as operações de curadoria identifiquem registros pelo horizon_id, nunca pelo id numérico."

## Clarifications

### Session 2026-12-09

- Q: Quando o arquivo `horizon_ids_canonical.json` não existir dentro de um `exports_canonical.zip` importado, a importação deve prosseguir com aviso ou ser bloqueada? (FR-001) → A: Prosseguir com a importação normalmente, exibindo aviso explícito de arquivo ausente e reportando os registros sem `horizon_id`.
- Q: Além da busca nas listagens, o `horizon_id` deve ser exibido apenas na tela de detalhe do registro ou também como uma coluna visível nas tabelas de listagem das 15 entidades? (FR-007) → A: Exibir `horizon_id` apenas na tela de detalhe (com opção fácil de copiar), mantendo a busca por `horizon_id` ativa nas listagens.
- Q: Quando muitas linhas ficarem sem `horizon_id` em uma importação (por exemplo, centenas ou milhares caso `horizon_ids_canonical.json` esteja ausente), como o resumo da importação deve apresentar essa lista ao curador? (FR-005) → A: Retornar totais exatos por entidade + total geral + lista detalhada limitada a uma amostra de até 100 itens (indicando quantos adicionais foram omitidos).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Associar e persistir o `horizon_id` em cada registro importado do Horizon (Priority: P1)

Um curador autenticado importa um arquivo `exports_canonical.zip` na aba Horizon (seja por upload manual ou via sincronização do GitHub). Durante a importação das 15 entidades do Horizon, o sistema lê automaticamente o arquivo `horizon_ids_canonical.json` presente no pacote, associa cada registro pelo par `(entity_type, id)` e grava o `horizon_id` estável em cada linha importada. Quando o curador importa posteriormente um novo `exports_canonical.zip` gerado em outra data (onde os identificadores numéricos `id` podem ter mudado após recriação da base pelo ETL), o mesmo pesquisador, grupo, iniciativa ou campus continua apresentando exatamente o mesmo `horizon_id`.

**Why this priority**: Esta é a fundação obrigatória de toda a iniciativa "Curadoria como fonte de verdade" (Issues #4 a #8). Sem o `horizon_id` gravado em cada registro, nenhuma operação de correção ou fusão consegue sobreviver à recriação semanal da base pelo `horizon_etl`.

**Independent Test**: Importar um `exports_canonical.zip` contendo `horizon_ids_canonical.json` e registros nas 15 entidades do Horizon; verificar que cada registro importado recebe o `horizon_id` correspondente ao seu par `(entity_type, id)`. Em seguida, importar um segundo pacote com os mesmos registros sob novos `id` numéricos mas mesmos `horizon_id` e confirmar que os `horizon_id` permanecem preservados e corretos.

**Acceptance Scenarios**:

1. **Given** um pacote `exports_canonical.zip` contendo `horizon_ids_canonical.json` e dados nas 15 entidades do Horizon, **When** o curador importa o pacote na aba Horizon, **Then** cada registro importado tem seu campo `horizon_id` preenchido a partir da correspondência pelo par `(entity_type, id)` (incluindo o mapeamento de pesquisadores e estudantes para o tipo de entidade `person`).
2. **Given** que o curador importou um pacote de uma data anterior e posteriormente importa um pacote mais recente em que o mesmo pesquisador recebeu um `id` numérico diferente, **When** o curador consulta esse pesquisador após a segunda importação, **Then** o registro exibe exatamente o mesmo `horizon_id` da importação anterior.
3. **Given** que a base local é consultada pelas operações internas de curadoria, **When** um registro do Horizon é recuperado por sua identidade estável, **Then** o sistema consegue localizar unicamente o registro pelo `horizon_id` (além de mantê-lo disponível na representação do registro), sem depender do `id` numérico como identidade durável.

---

### User Story 2 - Exibir o `horizon_id` nos detalhes e permitir busca por `horizon_id` (Priority: P2)

Ao revisar ou conferir um registro na aba Horizon, o curador precisa enxergar claramente o `horizon_id` do registro na tela de detalhe (e poder copiá-lo facilmente para referência ou conferência no `horizon_etl`) e também conseguir localizar rapidamente qualquer registro digitando o `horizon_id` completo ou parcial no campo de busca da listagem.

**Why this priority**: Permite ao curador auditar, conferir e localizar registros pela mesma identidade usada pelo `horizon_etl` e pelos futuros registros e relatórios de curadoria.

**Independent Test**: Abrir a listagem de qualquer uma das 15 entidades do Horizon, buscar pelo `horizon_id` (exato ou parcial) de um registro específico e confirmar que o registro correto aparece nos resultados; abrir a tela de detalhe do registro e confirmar que o `horizon_id` está visível e legível.

**Acceptance Scenarios**:

1. **Given** um registro importado em qualquer uma das 15 entidades do Horizon com `horizon_id` preenchido (ex.: `person:lattes:0059221043399777` ou `campus:serra`), **When** o curador abre a tela de detalhe desse registro, **Then** o `horizon_id` é exibido claramente em destaque nos detalhes do registro.
2. **Given** que o curador está na listagem de uma entidade do Horizon, **When** digita um `horizon_id` completo ou um trecho dele na barra de busca, **Then** a listagem retorna os registros cujo `horizon_id` corresponde ao termo buscado, sem quebrar as buscas existentes por nome ou por `id` numérico.
3. **Given** um registro que excepcionalmente ficou sem `horizon_id` (por ausência no `horizon_ids_canonical.json`), **When** o curador abre a tela de detalhe, **Then** o campo indica claramente que o registro não possui `horizon_id` associado em vez de exibir erro ou valor quebrado.

---

### User Story 3 - Relatar linhas importadas sem `horizon_id` ao final da importação (Priority: P2)

Quando um pacote `exports_canonical.zip` possui registros em alguma das 15 entidades que não têm entrada correspondente em `horizon_ids_canonical.json` (ou quando `horizon_ids_canonical.json` está ausente no pacote), o curador precisa ser informado imediatamente no resumo da importação sobre quais entidades e registros ficaram sem `horizon_id`, para poder identificar falhas no pacote antes de iniciar a curadoria.

**Why this priority**: Garante transparência e cumpre o critério de aceite da Issue #4 ("Toda linha importada das 15 tabelas tem `horizon_id` preenchido, ou a importação lista as que ficaram sem"), impedindo que lacunas de identidade passem despercebidas.

**Independent Test**: Importar um `exports_canonical.zip` no qual propositalmente dois registros de entidades distintas não constam em `horizon_ids_canonical.json` e verificar que a importação conclui e lista explicitamente quais entidades/registros ficaram sem `horizon_id` (incluindo contagem e identificação de cada registro ausente).

**Acceptance Scenarios**:

1. **Given** um `exports_canonical.zip` em que 100% dos registros das 15 entidades possuem correspondência em `horizon_ids_canonical.json`, **When** a importação termina, **Then** o resumo confirma que todas as linhas importadas receberam `horizon_id` (zero registros sem `horizon_id`).
2. **Given** um `exports_canonical.zip` em que alguns registros não têm entrada correspondente em `horizon_ids_canonical.json`, **When** a importação termina, **Then** o resumo da importação lista as linhas que ficaram sem `horizon_id` (entidade, `id` numérico e rótulo/nome quando disponível), permitindo inspeção pelo curador.
3. **Given** um `exports_canonical.zip` antigo ou incompleto que não contém o arquivo `horizon_ids_canonical.json`, **When** o curador tenta importar o pacote, **Then** a importação não trava silenciosamente: registra que nenhum `horizon_id` pôde ser associado e sinaliza claramente que o arquivo de identidades estava ausente e quais linhas ficaram sem `horizon_id`.

---

### Edge Cases

- **Pesquisadores e Estudantes compartilhando o mesmo `entity_type`**: No `horizon_ids_canonical.json`, tanto registros de pesquisadores (`researchers`) quanto de estudantes (`students`) utilizam `entity_type = "person"`. A correspondência deve mapear ambas as entidades para `person` corretamente sem colisão entre tabelas.
- **Formato encapsulado de `horizon_ids_canonical.json`**: O arquivo traz os registros dentro da chave `ids` (junto com metadados como `rule_version` e `generated_at`), podendo em testes ou versões antigas aparecer como lista direta; o leitor deve suportar o formato encapsulado padrão com segurança e rejeitar JSON malformado com mensagem clara.
- **Preservação do `horizon_id` na exportação canônica**: Enquanto a exportação do ZIP ainda existir (antes da Issue #7), o campo `horizon_id` adicionado localmente para curadoria não deve corromper nem introduzir colunas inesperadas nos arquivos `*_canonical.json` originais quando eles originalmente não continham essa coluna.
- **Registros criados manualmente na base local**: Caso o curador crie um registro novo localmente na aba Horizon (que ainda não veio do ETL), o campo `horizon_id` pode iniciar vazio/nulo sem impedir a criação ou exibição do registro.
- **Base existente antes da atualização**: Ao abrir o aplicativo com uma base local já criada antes desta versão, a estrutura local deve ser atualizada automaticamente sem perda de dados existentes.
- **Caracteres especiais no `horizon_id` durante a busca**: `horizon_id` contém dois-pontos (`:`), barras (`/`) e hífens (ex.: `person:lattes:0059221043399777/education:h:1bdbc0a1e219`). A busca deve tratar esses caracteres literalmente sem erros de sintaxe ou interpretação especial.
- **Isolamento em relação às demais abas**: A aba Horizon legado e os demais programas (`src`, `egressos`, `egressos_dados`) não devem ser afetados por esta mudança.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Na importação de `exports_canonical.zip` na aba Horizon (tanto por arquivo local quanto por download do GitHub), o sistema DEVE ler o arquivo `horizon_ids_canonical.json` presente no pacote e construir o índice de identidades pela chave `(entity_type, id)`. Quando `horizon_ids_canonical.json` estiver ausente no pacote, a importação DEVE prosseguir normalmente, registrar a ausência do arquivo no resumo e reportar os registros importados que ficaram sem `horizon_id` com aviso explícito ao curador.
- **FR-002**: O sistema DEVE mapear cada uma das 15 entidades da aba Horizon para o respectivo `entity_type` do `horizon_ids_canonical.json`: `researchers` → `person`, `students` → `person`, `articles` → `article`, `research_groups` → `research_group`, `initiatives` → `initiative`, `advisorships` → `advisorship`, `awards` → `award`, `campuses` → `campus`, `organizations` → `organization`, `fellowships` → `fellowship`, `proficiencies` → `proficiency`, `professional_activities` → `professional_activity`, `knowledge_areas` → `knowledge_area`, `languages` → `language`, `research_productions` → `research_production`.
- **FR-003**: Para cada linha importada nas 15 entidades da aba Horizon, o sistema DEVE gravar o respectivo `horizon_id` encontrado pelo par `(entity_type, id)`.
- **FR-004**: O sistema DEVE disponibilizar consulta e resolução direta de qualquer registro da aba Horizon a partir de seu `horizon_id`, preparando a camada de identidade estável para que futuras operações de curadoria (edições e fusões) identifiquem registros exclusivamente pelo `horizon_id`, nunca pelo `id` numérico.
- **FR-005**: Ao concluir a importação do `exports_canonical.zip`, o sistema DEVE produzir e retornar no resumo da importação: (a) a indicação se `horizon_ids_canonical.json` estava presente no pacote, (b) o total geral e os totais exatos por entidade das linhas importadas das 15 entidades que ficaram sem `horizon_id`, e (c) uma lista detalhada com amostra de até 100 registros sem `horizon_id` (informando entidade, `id` numérico e nome/título quando disponível), indicando quantos itens adicionais foram omitidos quando o total exceder 100.
- **FR-006**: A interface da aba Horizon DEVE exibir o relatório de registros sem `horizon_id` quando houver ao menos um registro nessa situação após a importação (apresentando totais por entidade, a amostra detalhada de até 100 itens, a contagem de omitidos quando aplicável e aviso explícito caso `horizon_ids_canonical.json` estivesse ausente).
- **FR-007**: A tela de detalhe de qualquer uma das 15 entidades na aba Horizon DEVE exibir o `horizon_id` do registro em posição visível como identificador de referência somente leitura com ação de cópia rápida (e indicação clara caso esteja ausente), sem adicioná-lo como nova coluna nas tabelas de listagem.
- **FR-008**: A busca nas listagens das 15 entidades da aba Horizon DEVE encontrar registros por correspondência (exata ou parcial, insensível a maiúsculas/minúsculas) no campo `horizon_id`, mantendo o funcionamento integral das buscas já existentes por texto e por `id` numérico.
- **FR-009**: A atualização de bases locais pré-existentes (criadas em versões anteriores do aplicativo) DEVE ocorrer automaticamente sem exigir recriação manual da base nem perder dados já carregados.
- **FR-010**: A adição de `horizon_id` nos registros locais da aba Horizon NÃO DEVE corromper os arquivos `*_canonical.json` gerados caso o curador execute uma exportação canônica, nem afetar o funcionamento das abas Horizon legado, SRC, Egressos ou Egressos — Dados.

### Key Entities *(include if feature involves data)*

- **Identidade Horizon (`horizon_id`)**: Identificador estável e persistente atribuído pelo `horizon_etl` a cada registro de entidade (ex.: `person:lattes:0059221043399777`, `campus:serra`), imune à recriação dos `id` numéricos entre rodadas semanais.
- **Catálogo de Identidades (`horizon_ids_canonical.json`)**: Arquivo presente no `exports_canonical.zip` que relaciona cada par `(entity_type, id)` ao seu `horizon_id` oficial naquela rodada do ETL.
- **Registro sem `horizon_id` (`MissingHorizonIdItem`)**: Item de diagnóstico produzido durante a importação quando uma linha de uma das 15 entidades não encontra correspondência em `horizon_ids_canonical.json`, contendo a entidade, o `id` numérico e um rótulo descritivo do registro.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% dos registros presentes nas 15 entidades da aba Horizon que possuem entrada correspondente em `horizon_ids_canonical.json` recebem seu `horizon_id` corretamente durante a importação.
- **SC-002**: Ao importar dois pacotes `exports_canonical.zip` de datas distintas nos quais um mesmo registro possui `id` numérico diferente mas o mesmo `horizon_id`, o registro apresenta 100% o mesmo `horizon_id` após ambas as importações.
- **SC-003**: 100% das linhas importadas das 15 entidades que não possuam entrada correspondente em `horizon_ids_canonical.json` são reportadas explicitamente no resumo da importação (0 lacunas silenciosas).
- **SC-004**: O curador consegue localizar qualquer registro em qualquer uma das 15 entidades buscando por seu `horizon_id` (completo ou parcial) e visualizar o `horizon_id` na tela de detalhe sem etapas adicionais.
- **SC-005**: Nenhuma regressão ocorre na importação/exportação das demais abas do sistema (`horizon` legado, `src`, `egressos`, `egressos_dados`).

## Assumptions

- O escopo desta entrega (1/5 — Issue #4) foca exclusivamente na aba **Horizon v2** (as 15 entidades que consomem `exports_canonical.zip` do `horizon_etl`), deixando a aba Horizon legado intacta.
- O `horizon_id` é um identificador atribuído pelo `horizon_etl` e exibido como referência somente leitura na tela de detalhe (o curador não edita manualmente o `horizon_id`).
- O registro de operações de curadoria (`set_field` e `merge`), o envio de `data/curation/horizon_curations.json` e a leitura de `curation_report.json` pertencem às próximas especificações da série (Issues #5, #6, #7 e #8), que utilizarão diretamente a identidade `horizon_id` estabelecida nesta especificação.
- A busca por `horizon_id` integra-se à barra de busca já existente em cada listagem de entidade da aba Horizon, sem exigir uma tela de busca separada.
