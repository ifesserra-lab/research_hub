# Feature Specification: Bolsistas × Cota × Sexo a partir das Listagens de Matrícula

**Feature Branch**: `043-listagens-cota`  
**Created**: 2026-12-02  
**Status**: Draft (clarificado em 2026-12-02)  
**Input**: User description: "Permitir que o Research Hub responda: entre os alunos que tiveram bolsa de pesquisa, quantos são cotistas, por sexo? Usando as listagens oficiais de matrícula (listagem_AAAA_S.xlsx) cruzadas por nome com as bolsas do pacote canônico do Horizon já importado, sem alterar outros repositórios."

## Clarifications

### Session 2026-12-02

- Q: Como definir "cotista" e tratar `Desc_Cota` em branco? → A: Cotista é a matrícula cuja `Desc_Cota` está preenchida e não é "Não possui" nem "Ampla Concorrência" **e** cuja `Desc_Forma_Ingresso_Matricula` também não é análoga a esses valores (ampla concorrência ou sem cota, ex.: "Ampla Concorrência", "M9 - Enem - Ampla Concorrência", "Pós-Graduação - Ampla Concorrência"), por regra determinística de comparação normalizada mantida no núcleo Rust e coberta por testes. Cota de reserva com forma de ingresso de ampla concorrência → **não cotista**, contada no indicador de qualidade "divergência Cota × Forma". `Desc_Cota` em branco → "não informado".
- Q: Mesmo nome normalizado com várias matrículas e mesma data de nascimento é a mesma pessoa? → A: Sim. Na importação, matrículas com mesmo nome normalizado **e** mesma data de nascimento são agrupadas em uma única pessoa; a data de nascimento é usada apenas em memória durante a importação e nunca é armazenada (só o identificador do agrupamento persiste). Datas de nascimento diferentes → continua ambíguo.
- Q: Qual matrícula/cota vale para a pessoa e bolsas anteriores à cobertura das listagens entram? → A: Vale a matrícula cujos períodos se sobrepõem às datas da bolsa (contemporânea); sem sobreposição, a matrícula mais recente. Todas as pessoas com bolsa permanecem no universo; o painel de cobertura separa "bolsa anterior aos períodos importados" de "sem correspondência".
- Q: Voluntários e orientações canceladas contam como bolsistas? → A: Sim, todos com `fellowship` contam (inclusive canceladas); pessoa = `person_id` distinto; há recorte/filtro remunerada × voluntária, com padrão "todas".
- Q: Qual granularidade e onde aplicar a supressão? → A: Resposta principal em cotista / não cotista / não informado × sexo; detalhe de cota em macrocategorias fixas (Escola Pública; Escola Pública + renda; PPI; PcD; Outras) mapeadas deterministicamente no núcleo Rust; limiar 5 + supressão complementar sobre essas tabelas; rótulos brutos de cota não são exibidos.
- Q: Quais formas de ingresso são "análogas" a "Ampla Concorrência"/"Não possui"? → A: Apenas as que contêm "ampla concorrência" (normalizado) ou equivalem a "não possui". Transferência, Portador de Diploma e Análise de Currículo são neutras: nesses casos decide `Desc_Cota`.
- Q: Partículas de ligação nos nomes (ex. fictício: "Ana do Teste Silva" no registro acadêmico × "Ana Teste Silva" no Horizon) devem impedir o vínculo? → A: Não. A normalização de nomes ignora de/da/do/dos/das/e (salvo se o nome só tiver partículas). Nos dados reais isso vincula 1 bolsista a mais e não cria homônimos.
- Q: Em qual macrocategoria entram os cotistas quilombolas? → A: Em PPI (como a categoria "PPIIEO" das listagens já agrupa).

## Contexto

O Research Hub já possui, importado do pacote canônico do Horizon (aba Horizon v2, spec 039, tabela de orientações com a coluna JSON `advisorships`), o cadastro de orientações com bolsa (`fellowship` com nome, valor e patrocinador), estudante (`person_id`, `person_name`), orientador, datas e situação. Falta a dimensão socioeconômica: quem é cotista e qual o sexo. Essa informação existe nas **listagens oficiais de matrícula** do Campus Serra (`listagem_AAAA_S.xlsx`, todos os cursos, períodos de 2024/1 a 2026/2, 6 arquivos).

Cada planilha tem uma linha de título (com variações reais de redação, ex.: "Semestres letivo"/"Semestre letivo" e diferentes tipos de travessão), seguida do cabeçalho `Matrícula | Nome | Curso | Situação Matrícula | Sexo | Nascimento | Desc_Forma_Ingresso_Matricula | Desc_Cota`. O mesmo aluno aparece em vários períodos e pode ter mais de uma matrícula (ex.: técnico integrado e depois graduação ou mestrado). Não há CPF em nenhuma das fontes: o vínculo é feito por **nome normalizado**, e matrículas de uma mesma pessoa são agrupadas por nome normalizado + data de nascimento (usada só em memória).

Os dados são **dados pessoais sensíveis (LGPD)**: raça (via cota), renda, escola pública, deficiência e data de nascimento. Por isso a feature aplica minimização de dados, restringe o acesso à mesma sessão autenticada da aba `egressos-dados` (login GitHub restrito à organização `ifesserra-lab`, spec 036) e suprime células pequenas nas saídas agregadas.

As planilhas ficam apenas na máquina do usuário (pasta sugerida `dados-locais/listagens/`, ignorada pelo Git) e nunca são versionadas nem enviadas a qualquer serviço. Nenhum outro repositório (pnp-dados, indicadores_ifes, indicadores-dados-listagem) é alterado.

### Perfil dos dados reais (somente agregados, 2026-12-02)

- Listagens: 15.086 linhas, 4.750 matrículas distintas, 25 cursos; 282 linhas com `Desc_Cota` em branco; `Desc_Cota` contém "Não possui" e "Ampla Concorrência" como valores distintos de não cota; nenhuma matrícula diverge entre períodos em nome, sexo, curso, situação, forma ou cota; 266 nomes normalizados têm mais de uma matrícula, dos quais 265 com a mesma data de nascimento.
- Bolsas: 483 orientações com `fellowship` = 365 pessoas distintas (`person_id`); 126 pessoas só com bolsas voluntárias; 76 orientações canceladas.
- Cruzamento esperado com as regras desta spec: 268 vinculados, 0 ambíguos, 90 com bolsa anterior aos períodos importados, 7 sem correspondência.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Importar listagens de matrícula de uma pasta local (Priority: P1) 🎯 MVP

O pesquisador autenticado escolhe uma pasta (ou arquivos) com as listagens `listagem_AAAA_S.xlsx`, sugerida por padrão em `dados-locais/listagens/`. O sistema lê todas as planilhas, identifica o período de cada uma, agrupa as matrículas por pessoa (nome normalizado + data de nascimento, sem armazenar a data) e informa o resultado da importação (arquivos lidos, linhas válidas, matrículas únicas, pessoas, linhas rejeitadas). Reimportar substitui integralmente a importação anterior.

**Why this priority**: Sem a base de cota/sexo nada mais é possível; é a fundação das demais histórias.

**Independent Test**: Importar uma pasta com 2 planilhas de exemplo e conferir o resumo (arquivos, linhas, matrículas, pessoas) e que a data de nascimento não foi armazenada; reimportar e conferir que não há duplicação.

**Acceptance Scenarios**:

1. **Given** uma pasta com planilhas `listagem_2024_1.xlsx` e `listagem_2024_2.xlsx` válidas, **When** o usuário autenticado inicia a importação, **Then** o sistema exibe o total de arquivos, linhas lidas, matrículas únicas, pessoas agrupadas e quaisquer linhas rejeitadas com o motivo.
2. **Given** uma matrícula presente em 3 períodos, **When** a importação termina, **Then** ela existe uma única vez na base consolidada, com a lista de períodos em que apareceu e os valores do período mais recente.
3. **Given** duas matrículas com o mesmo nome normalizado e a mesma data de nascimento, **When** a importação termina, **Then** ambas pertencem à mesma pessoa e nenhuma data de nascimento é persistida.
4. **Given** duas matrículas com o mesmo nome normalizado e datas de nascimento diferentes, **When** a importação termina, **Then** pertencem a pessoas distintas (homônimos).
5. **Given** uma importação anterior, **When** o usuário importa novamente a mesma pasta (ou outra), **Then** os dados anteriores são substituídos por completo e o resultado é o mesmo para a mesma entrada (idempotente).
6. **Given** uma planilha em que a linha de cabeçalho esperada não é encontrada ou falta coluna obrigatória, **When** importada, **Then** o sistema rejeita aquele arquivo com mensagem clara, sem interromper os demais arquivos válidos.
7. **Given** uma planilha cuja linha de título está ausente ou tem redação diferente, **When** o cabeçalho é encontrado, **Then** o arquivo é importado com o período extraído do nome do arquivo e o resumo registra um aviso; se o título indicar período diferente do nome do arquivo, o arquivo é rejeitado.

---

### User Story 2 - Cruzar bolsistas com cota e sexo, relatando cobertura (Priority: P1)

Com as listagens importadas, o sistema vincula cada bolsista (pessoa distinta por `person_id` com ao menos uma orientação com `fellowship`) às pessoas da listagem por nome normalizado e classifica cada bolsista como **vinculado**, **ambíguo** (o nome corresponde a duas ou mais pessoas distintas da listagem), **bolsa anterior aos períodos importados** (sem correspondência e todas as suas bolsas terminaram antes do início do primeiro período importado) ou **sem correspondência**. Para vinculados, escolhe a matrícula contemporânea à bolsa. Nunca escolhe um candidato por palpite.

**Why this priority**: É o núcleo analítico; sem o cruzamento honesto e a cobertura, os números seriam enganosos.

**Independent Test**: Com um conjunto pequeno de bolsistas e listagens de teste contendo um caso vinculado, um sem correspondência, um com bolsa anterior, um homônimo (datas de nascimento diferentes), uma pessoa com duas matrículas e variações de acento/caixa/espaços/pontuação, conferir a classificação e a matrícula escolhida de cada um.

**Acceptance Scenarios**:

1. **Given** um bolsista "José da Conceição" e uma listagem com "JOSE DA CONCEICAO ", **When** o cruzamento é executado, **Then** ambos são vinculados como a mesma pessoa.
2. **Given** um nome de bolsista que não existe nas listagens e com alguma bolsa terminando no período coberto ou depois, **When** o cruzamento é executado, **Then** ele aparece como "sem correspondência" e fica fora das contagens por cota/sexo.
3. **Given** um nome de bolsista sem correspondência cujas bolsas terminaram todas antes do primeiro período importado, **When** o cruzamento é executado, **Then** ele aparece como "bolsa anterior aos períodos importados", separado de "sem correspondência".
4. **Given** um nome que corresponde a duas pessoas distintas da listagem (datas de nascimento diferentes), **When** o cruzamento é executado, **Then** o bolsista é marcado "ambíguo", listado para revisão e excluído das contagens por cota/sexo.
5. **Given** um bolsista vinculado a uma pessoa com duas matrículas (ex.: técnico integrado em 2024 e graduação em 2026) e uma bolsa de 2024, **When** o cruzamento é executado, **Then** a cota e a forma de ingresso consideradas são as da matrícula cujos períodos se sobrepõem à bolsa.
6. **Given** um bolsista vinculado cujas bolsas não se sobrepõem a nenhum período de suas matrículas, **When** o cruzamento é executado, **Then** é usada a matrícula com o período mais recente.
7. **Given** o cruzamento concluído, **When** o usuário consulta a cobertura, **Then** vê os totais de vinculados, ambíguos, bolsa anterior aos períodos importados e sem correspondência, e o percentual vinculado.
8. **Given** a mesma matrícula repetida em vários períodos, **When** o cruzamento é executado, **Then** isso não é tratado como homônimo.

---

### User Story 3 - Visualizar bolsistas × cota × sexo e forma de ingresso (Priority: P1)

O usuário abre uma visão analítica com tabela e gráfico mostrando, entre os bolsistas vinculados, a resposta principal **cotista / não cotista / não informado × sexo**, o detalhe dos cotistas por **macrocategoria de cota × sexo** e a distribuição por **forma de ingresso**, ao lado do painel de cobertura e do indicador de qualidade "divergência Cota × Forma". Um filtro de tipo de bolsa (todas / remunerada / voluntária, padrão "todas") recalcula todas as agregações.

**Why this priority**: É a resposta final à pergunta do usuário.

**Independent Test**: Com dados de teste conhecidos, conferir que os totais da tabela e do gráfico coincidem com a contagem esperada, que o painel de cobertura soma ao total de bolsistas considerados e que o filtro de tipo de bolsa altera os totais como esperado.

**Acceptance Scenarios**:

1. **Given** bolsistas vinculados, **When** o usuário abre a visão, **Then** vê a tabela e o gráfico cotista / não cotista / não informado × sexo e o total de cotistas por sexo.
2. **Given** um vinculado com `Desc_Cota` de reserva de vagas e forma de ingresso de ampla concorrência, **When** a visão é exibida, **Then** ele é contado como não cotista e incluído no indicador "divergência Cota × Forma".
3. **Given** um vinculado com `Desc_Cota` "Ampla Concorrência", "Não possui" ou em branco, **When** a visão é exibida, **Then** os dois primeiros contam como não cotista e o branco como "não informado".
4. **Given** a visão aberta, **When** o usuário consulta o detalhe, **Then** vê os cotistas por macrocategoria (Escola Pública; Escola Pública + renda; PPI; PcD; Outras) × sexo, sem rótulos brutos de cota.
5. **Given** a visão aberta, **When** o usuário consulta a forma de ingresso, **Then** vê a distribuição dos bolsistas vinculados por forma de ingresso agrupada nas mesmas regras determinísticas (rótulos normalizados: espaços colapsados e grafias equivalentes unificadas).
6. **Given** o filtro "remunerada", **When** aplicado, **Then** só entram bolsistas com ao menos uma bolsa remunerada (valor maior que zero e patrocinador diferente de "Voluntário"); com "voluntária", só os que têm apenas bolsas voluntárias.
7. **Given** a cobertura, **When** a visão é exibida, **Then** vinculados + ambíguos + bolsa anterior + sem correspondência = total de bolsistas considerados no filtro.
8. **Given** nenhuma listagem importada, **When** o usuário abre a visão, **Then** vê um estado vazio orientando a importar as listagens.

---

### User Story 4 - Proteger dados sensíveis e suprimir células pequenas (Priority: P1)

A funcionalidade só é acessível na sessão autenticada de `egressos-dados` (membro da organização `ifesserra-lab`). Nas saídas agregadas, células com contagem abaixo do limiar mínimo são suprimidas (exibidas como "< N") com supressão complementar, para evitar reidentificação. Listas nominais (sem correspondência / ambíguos) só aparecem na área autenticada. Os dados importados nunca saem do computador por nenhum canal do aplicativo.

**Why this priority**: Obrigação de conformidade com a LGPD; sem isso a feature não pode ser liberada.

**Independent Test**: Sem sessão, tentar acessar importação, visão, listas e limpeza e confirmar bloqueio; com sessão, confirmar que células abaixo do limiar não mostram o número exato nem podem ser deduzidas pelos totais; confirmar que o contexto do assistente de IA, as exportações e o envio ao GitHub não contêm dados desta feature.

**Acceptance Scenarios**:

1. **Given** um usuário sem a sessão autenticada de `egressos-dados`, **When** tenta importar, consultar a visão, as listas ou limpar os dados, **Then** o acesso é negado com orientação para autenticar-se (inclusive em chamadas diretas aos comandos do núcleo).
2. **Given** uma célula de macrocategoria × sexo com contagem menor que o limiar, **When** a visão é exibida, **Then** ela aparece suprimida ("< N") e os totais por linha/coluna não permitem recuperar o valor por subtração (supressão complementar).
3. **Given** a importação concluída, **When** qualquer resposta agregada da visão é inspecionada, **Then** não contém data de nascimento, matrícula nem rótulo bruto de cota.
4. **Given** dados de listagem importados, **When** o assistente de IA monta o contexto, uma exportação ZIP/snapshot é gerada ou um envio ao GitHub é feito, **Then** nenhuma tabela, contagem ou valor desta feature é incluído.
5. **Given** dados importados, **When** o usuário autenticado aciona "Limpar dados importados", **Then** todas as listagens, pessoas e vínculos desta feature são removidos da base local.

---

### User Story 5 - Revisar nomes sem correspondência e ambíguos (Priority: P2)

O usuário autenticado consulta a lista de bolsistas sem correspondência, com bolsa anterior aos períodos importados e ambíguos (nome do bolsista, bolsas, quantidade e cursos das pessoas candidatas) para avaliar a qualidade do cruzamento e corrigir a origem dos dados fora do sistema.

**Why this priority**: Aumenta a confiança nos números, mas a resposta principal já funciona sem isso.

**Independent Test**: Com dados de teste contendo homônimos e ausentes, conferir que cada grupo é listado com seus candidatos e que nenhum é incluído nas contagens.

**Acceptance Scenarios**:

1. **Given** bolsistas ambíguos, **When** o usuário abre a lista de revisão, **Then** cada um aparece com o número de pessoas candidatas e seus cursos (sem matrícula), sem ser vinculado automaticamente.
2. **Given** bolsistas sem correspondência ou com bolsa anterior, **When** o usuário abre a lista, **Then** cada um aparece com o nome, a situação e as bolsas associadas.
3. **Given** um bolsista sem correspondência cujo primeiro e último nome coincidem com uma pessoa da listagem, **When** listado, **Then** é sinalizado como "possível variação de nome" apenas para revisão, sem vínculo automático.

---

### Edge Cases

- Linha de título ausente ou com redação diferente: arquivo importado com período do nome do arquivo e aviso; título com período diferente do nome do arquivo: arquivo rejeitado.
- Cabeçalho não encontrado, colunas faltantes ou renomeadas: arquivo rejeitado com mensagem, demais seguem.
- Arquivo que não segue o padrão de nome `listagem_AAAA_S.xlsx` ou não é `.xlsx`: ignorado e relatado.
- Linhas vazias, sem matrícula, sem nome ou sem data de nascimento: rejeitadas e contadas (a data é necessária ao agrupamento por pessoa).
- Valores de Sexo diferentes de M/F ou em branco: contados como "não informado" e mostrados na visão.
- `Desc_Cota` em branco: "não informado" (nem cotista nem não cotista).
- `Desc_Cota` de reserva de vagas com forma de ingresso de ampla concorrência: não cotista e contado na divergência Cota × Forma; `Desc_Cota` "Não possui"/"Ampla Concorrência" com forma de ingresso de ação afirmativa: não cotista e também contado na divergência.
- Mesma matrícula com valores divergentes entre períodos (não ocorre nos dados reais, mas deve ser testado com dados sintéticos): prevalece o período mais recente; divergências não alteram a unicidade da matrícula.
- Mesmo nome com matrículas distintas e mesma data de nascimento (mudança de curso, reingresso): uma única pessoa; a matrícula considerada é a contemporânea à bolsa.
- Mesmo nome com datas de nascimento diferentes: pessoas distintas; o bolsista com esse nome é ambíguo.
- Nomes com acentos, cedilha, caixa mista, apóstrofos, hífens, pontuação, espaços duplicados ou nas pontas, ou com/sem partículas de ligação (de, da, do, dos, das, e): normalizados antes de comparar.
- Bolsista com várias bolsas: contado uma única vez como pessoa (`person_id`); para a escolha da matrícula, as bolsas são avaliadas da mais recente para a mais antiga e vale a primeira com sobreposição.
- Bolsa sem data de término: considerada em curso até a data atual; sem data de início: sobreposição avaliada só pelo término.
- Orientação cancelada com bolsa: conta como bolsa.
- Pasta inexistente, vazia ou sem permissão de leitura: erro claro, base anterior preservada.
- Falha no meio da importação: nenhuma importação parcial; a base anterior permanece intacta.
- Todas as células abaixo do limiar: a visão informa que os dados são insuficientes para exibição sem expor números.
- Pacote do Horizon sem bolsistas importados: a visão informa a ausência e orienta a importar o pacote.
- Sem conexão de rede: a sessão de `egressos-dados` não pode ser aberta (spec 036), logo a feature fica indisponível offline; o restante do aplicativo segue funcionando.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema MUST permitir ao usuário autenticado escolher uma pasta local ou um ou mais arquivos `.xlsx` para importar, sugerindo por padrão `dados-locais/listagens/`.
- **FR-002**: O sistema MUST ler apenas arquivos `listagem_AAAA_S.xlsx`, tomando o período (ano/semestre) do **nome do arquivo** como fonte de verdade; a linha de título é verificação tolerante (aceita variações de redação e de travessão): ausente → aviso; período divergente do nome → arquivo rejeitado. Os demais arquivos são ignorados e relatados.
- **FR-003**: O sistema MUST localizar a linha de cabeçalho esperada (`Matrícula`, `Nome`, `Curso`, `Situação Matrícula`, `Sexo`, `Nascimento`, `Desc_Forma_Ingresso_Matricula`, `Desc_Cota`) e rejeitar o arquivo com mensagem clara se não a encontrar, sem interromper os arquivos válidos.
- **FR-004**: O sistema MUST NOT armazenar a data de nascimento (nem hash dela); MUST usá-la apenas em memória, durante a importação, para agrupar matrículas por pessoa; MUST armazenar apenas matrícula, nome, nome normalizado, curso, situação, sexo, forma de ingresso, cota, períodos de ocorrência e identificador da pessoa agrupada.
- **FR-005**: O sistema MUST consolidar registros por matrícula, registrando os períodos em que aparecem e usando os valores do período mais recente em caso de divergência.
- **FR-006**: A importação MUST ser idempotente: reimportar substitui integralmente a importação anterior, e importações com a mesma entrada produzem o mesmo resultado (inclusive os identificadores de pessoa agrupada).
- **FR-007**: A importação MUST ser atômica: em caso de falha, a base anterior permanece intacta.
- **FR-008**: O sistema MUST apresentar o resumo da importação (arquivos lidos/rejeitados/com aviso, linhas lidas/rejeitadas com motivo, matrículas únicas, pessoas agrupadas, períodos).
- **FR-009**: O sistema MUST considerar bolsista toda pessoa distinta (`person_id`) com ao menos uma orientação com `fellowship` no pacote canônico do Horizon v2, inclusive orientações canceladas e bolsas voluntárias, e vinculá-la às pessoas da listagem por nome normalizado (sem acentos e cedilha, sem distinção de caixa, sem pontuação, apóstrofos e hífens, espaços aparados e colapsados).
- **FR-010**: O sistema MUST agrupar, na importação, matrículas com o mesmo nome normalizado e a mesma data de nascimento em uma única pessoa; matrículas com mesmo nome normalizado e datas diferentes são pessoas distintas.
- **FR-011**: O sistema MUST classificar cada bolsista em exatamente uma situação: vinculado (uma única pessoa candidata), ambíguo (duas ou mais pessoas candidatas), bolsa anterior aos períodos importados (nenhuma candidata e todas as bolsas terminadas antes do início do primeiro período importado) ou sem correspondência (nenhuma candidata nos demais casos).
- **FR-012**: O sistema MUST NOT escolher um candidato de forma arbitrária para ambíguos e MUST excluir ambíguos, bolsa anterior e sem correspondência das contagens por cota e sexo; MUST NOT vincular automaticamente nomes apenas parecidos (ex.: mesmo primeiro e último nome), apenas sinalizá-los na revisão.
- **FR-013**: Para cada bolsista vinculado, o sistema MUST usar a matrícula cujos períodos (semestre 1 = jan–jul, semestre 2 = ago–dez) se sobrepõem às datas de uma de suas bolsas, avaliando as bolsas da mais recente para a mais antiga; sem sobreposição, a matrícula com o período mais recente.
- **FR-014**: O sistema MUST contar cada bolsista uma única vez como pessoa, independentemente do número de bolsas e de matrículas.
- **FR-015**: O sistema MUST classificar a matrícula considerada como: **cotista** quando `Desc_Cota` está preenchida, não equivale a "Não possui" nem a "Ampla Concorrência" e `Desc_Forma_Ingresso_Matricula` não é de ampla concorrência/sem cota; **não informado** quando `Desc_Cota` está em branco; **não cotista** nos demais casos. A equivalência MUST ser por comparação normalizada (sem acentos, caixa, espaços duplicados), com a lista de formas de ingresso de ampla concorrência/sem cota definida de forma determinística no núcleo Rust (toda forma que contenha "ampla concorrência" ou equivalha a "não possui") e coberta por testes.
- **FR-016**: O sistema MUST calcular o indicador de qualidade "divergência Cota × Forma": quantidade de vinculados com cota de reserva e forma de ampla concorrência, e com cota "Não possui"/"Ampla Concorrência" e forma de ação afirmativa.
- **FR-017**: O sistema MUST mapear deterministicamente, no núcleo Rust, cada cota de reserva para exatamente uma macrocategoria, nesta precedência: **PcD** (menciona deficiência) → **PPI** (menciona preto, pardo, indígena, PPIIEO ou quilombola) → **Escola Pública + renda** (escola pública com renda ≤ limite) → **Escola Pública** (demais de escola pública) → **Outras**; o mapeamento MUST ser coberto por testes com todos os rótulos conhecidos.
- **FR-018**: O sistema MUST fornecer agregações de bolsistas vinculados por cotista/não cotista/não informado × sexo, por macrocategoria × sexo e por forma de ingresso normalizada, e MUST NOT exibir rótulos brutos de cota.
- **FR-019**: O sistema MUST oferecer o filtro de tipo de bolsa (todas / remunerada / voluntária; padrão "todas"), em que remunerada = ao menos uma bolsa com valor maior que zero e patrocinador diferente de "Voluntário", e voluntária = as demais; o filtro MUST aplicar-se às agregações e à cobertura.
- **FR-020**: O sistema MUST exibir uma visão analítica (tabela e gráfico) com a resposta principal, o detalhe por macrocategoria, a forma de ingresso, o painel de cobertura (vinculados, ambíguos, bolsa anterior, sem correspondência e percentual vinculado, cuja soma coincide com o total de bolsistas considerados) e o indicador de divergência Cota × Forma.
- **FR-021**: O sistema MUST suprimir, em todas as tabelas agregadas exibidas, células com contagem abaixo de um limiar configurável (padrão 5), exibindo "< N", e MUST aplicar supressão complementar para que nenhum valor suprimido seja recuperável por subtração a partir de totais ou de outras células exibidas.
- **FR-022**: O sistema MUST restringir importação, visão, listas nominais e limpeza à sessão autenticada de `egressos-dados` (membro da organização `ifesserra-lab`), validada no núcleo Rust em cada comando, negando acesso caso contrário.
- **FR-023**: O sistema MUST permitir consultar a lista de revisão de bolsistas ambíguos, com bolsa anterior e sem correspondência (nome do bolsista, bolsas, situação, quantidade e cursos das pessoas candidatas, sem matrícula), disponível somente na área autenticada.
- **FR-024**: O sistema MUST manter todos os dados e processamento localmente; MUST excluir as tabelas desta feature do contexto do assistente de IA (spec 042), das exportações ZIP/snapshot e do envio ao GitHub (spec 038); e MUST NOT incluir as planilhas ou dados importados em commits ou sincronizações.
- **FR-025**: O sistema MUST oferecer a ação "Limpar dados importados", que remove por completo listagens, pessoas e vínculos desta feature da base local.
- **FR-026**: O sistema MUST NOT exigir alterações em outros repositórios (pnp-dados, indicadores_ifes, indicadores-dados-listagem).
- **FR-027**: Os metadados da nova entidade MUST ser declarados no registro central de entidades, a lógica de negócio MUST residir no núcleo Rust, e o front-end MUST acessar os recursos exclusivamente por `frontend/src/services/api.js`.
- **FR-028**: O sistema MUST exibir estados vazios orientativos quando não houver listagens importadas ou bolsistas disponíveis.
- **FR-029**: Valores de Sexo fora de M/F e `Desc_Cota` em branco MUST ser apresentados como "não informado" nas agregações.

### Key Entities

- **Listagem importada**: arquivo de origem de uma importação (nome, período ano/semestre, linhas lidas/rejeitadas, avisos, data da importação).
- **Matrícula**: registro consolidado por matrícula (matrícula, nome, nome normalizado, curso, situação, sexo, forma de ingresso, cota, períodos em que aparece, pessoa agrupada). Não contém data de nascimento.
- **Pessoa da listagem**: agrupamento de matrículas com mesmo nome normalizado e mesma data de nascimento (identificador estável entre reimportações da mesma entrada). Não contém data de nascimento.
- **Bolsista**: pessoa distinta (`person_id`) com ao menos uma orientação com bolsa no pacote canônico do Horizon v2 (nome, nome normalizado, bolsas com datas, valor e patrocinador; tipo remunerada/voluntária).
- **Vínculo bolsista–pessoa**: resultado do cruzamento, com situação (vinculado / ambíguo / bolsa anterior / sem correspondência), candidatos e matrícula considerada.
- **Agregado cota × sexo**: contagens de bolsistas vinculados por classificação de cotista, macrocategoria, sexo e forma de ingresso, já com supressão de células pequenas.
- **Cobertura do cruzamento**: totais por situação, percentual vinculado e indicador de divergência Cota × Forma.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A partir da sessão `egressos-dados` já autenticada, o pesquisador obtém a resposta "quantos bolsistas cotistas, por sexo" em até 3 ações (escolher pasta, importar, abrir a visão).
- **SC-002**: A importação das 6 listagens (cerca de 150 KB cada) é concluída em menos de 10 segundos em um computador de uso comum.
- **SC-003**: Reimportar a mesma entrada 2 vezes seguidas resulta em contagens idênticas em 100% das métricas, sem registros duplicados.
- **SC-004**: Em um conjunto de teste com casos conhecidos (vinculado, ausente, bolsa anterior, homônimo com datas diferentes, mesma pessoa com duas matrículas, variações de acento/caixa/espaço/pontuação), 100% dos bolsistas são classificados corretamente, a matrícula contemporânea é escolhida e 0 homônimos são vinculados automaticamente.
- **SC-005**: Em 100% das visões e para cada valor do filtro de tipo de bolsa, vinculados + ambíguos + bolsa anterior + sem correspondência = total de bolsistas considerados.
- **SC-006**: 0 células com contagem abaixo do limiar exibem o número exato ou são dedutíveis pelos totais, e 0 saídas contêm data de nascimento, matrícula ou rótulo bruto de cota.
- **SC-007**: 100% das tentativas de acesso sem a sessão autenticada da organização são negadas, inclusive por chamada direta aos comandos.
- **SC-008**: Nenhum arquivo de planilha ou dado importado aparece em alterações rastreáveis pelo Git, em sincronizações com GitHub, em exportações ZIP/snapshot ou no contexto do assistente de IA.
- **SC-009**: Testes de fixture cobrem a regra de cotista: "Ampla Concorrência", "Não possui" e em branco em `Desc_Cota` nunca resultam em cotista, e cota de reserva com forma de ampla concorrência resulta em não cotista com divergência registrada.
- **SC-010**: Verificação de aceitação com os dados reais locais (fora do repositório, somente agregados): 365 bolsistas, sendo 268 vinculados, 0 ambíguos, 90 com bolsa anterior aos períodos importados e 7 sem correspondência; entre os vinculados, **99 cotistas (46 F, 53 M)**, 158 não cotistas (42 F, 116 M) e 11 não informados (3 F, 8 M); por macrocategoria: PPI 57, Escola Pública + renda 19, Escola Pública 17, PcD 6, Outras 0. (Linha de base corrigida em 2026-12-02: a estimativa inicial de 100 cotistas usava um desempate ad hoc na escolha da matrícula; a regra R8 — maior período sobreposto à bolsa — dá 99, confirmado por cálculo independente. Atualizada de novo em 2026-12-02 ao passar a ignorar partículas de/da/do/dos/das/e nos nomes: 267→268 vinculados, 8→7 sem correspondência, não cotistas 157→158.)

## Assumptions

- As planilhas seguem o cabeçalho descrito e são fornecidas manualmente pelo usuário; a obtenção das planilhas está fora do escopo.
- O pacote canônico do Horizon v2 já está importado no aplicativo e contém `person_id`, `person_name`, datas e `fellowship` (nome, valor, patrocinador) nas orientações; há 483 orientações com bolsa, de 365 pessoas distintas.
- O vínculo entre bolsista e listagem é feito somente por nome normalizado; dentro da listagem, a data de nascimento (só em memória) agrupa matrículas da mesma pessoa. Sem CPF, nenhuma outra inferência de identidade é feita.
- A situação de matrícula nas listagens reflete a data de extração, não o período; não é usada para recortes temporais.
- O controle de acesso reutiliza o login de `egressos-dados` (spec 036), que exige rede e mantém a sessão só em memória; não há novo mecanismo de autenticação e a feature não funciona offline.
- Os dados importados ficam no SQLite local entre sessões (protegidos pelo gate em toda leitura) até serem substituídos ou removidos por "Limpar dados importados".
- Armazenamento segue a regra do projeto: banco SQLite local único, sem servidor.
- **Desvio declarado do Princípio IV da Constitution (CRUD completo)**: as entidades desta feature são somente importação/leitura (derivadas das planilhas oficiais), sem criar/editar/excluir individual; a justificativa deve constar no Complexity Tracking do plano.
- Fora de escopo: CRUD manual dos registros importados, resolução manual de homônimos, outros campi, exportação nominal ou agregada para fora do aplicativo e alterações em repositórios externos.
