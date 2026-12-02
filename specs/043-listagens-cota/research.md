# Research & Architecture Decisions: Bolsistas × Cota × Sexo (`043-listagens-cota`)

**Feature**: `043-listagens-cota`  
**Date**: 2026-12-02  
**Related Spec**: [spec.md](./spec.md)

> Toda inspeção de dados reais feita nesta fase foi **somente agregada**: estrutura das planilhas (título/cabeçalho), formato das colunas (ex.: `99/99/9999`) e valores distintos das colunas categóricas `Sexo`, `Desc_Forma_Ingresso_Matricula`, `Desc_Cota` e `Situação Matrícula`. Nenhum nome, matrícula ou data foi lido para fora do processo de análise, nem gravado em arquivo.

## R1. Leitor de `.xlsx`: crate `calamine = "=0.26.1"`

- **Decision**: usar `calamine` 0.26.1 (pinado com `=`), apenas o leitor `Xlsx`, sem features opcionais.
- **Rationale**:
  - Puro Rust, MIT, amplamente usado; lida com *shared strings*, *inline strings*, células mescladas e estilos, que aparecem nas listagens reais.
  - `rust-version` 1.73 ≤ `rust-version = 1.77.2` do projeto (as versões ≥ 0.33 exigem 1.83–1.89).
  - **Reutiliza o `zip 2.4.2` já presente no `Cargo.lock`** (as versões 0.28–0.30 puxam `zip 4.x`, duplicando o crate; a 0.27 força `zip 2.5`). Acrescenta ao lockfile só `calamine`, `quick-xml 0.31`, `encoding_rs`, `codepage`, `simdutf8`, `core_detect`, `multiversion_no_op`.
  - **Verificado offline**: em um crate de sondagem no scratchpad, `cargo fetch` seguido de `cargo build --offline --release` compilou; a leitura das 6 listagens reais (somente título, cabeçalho e contagens) levou ~0,12 s, muito abaixo da meta SC-002 (< 10 s). A mesma sondagem leu uma planilha sintética gerada com `zip` + `inlineStr` (base da R12).
- **Achado estrutural relevante**: nas listagens reais o título ocupa a linha 1 (célula mesclada), a linha 2 vem vazia e o **cabeçalho está na linha 3**; as datas de nascimento vêm como **texto** `dd/mm/aaaa` (shared strings), e a matrícula é alfanumérica. Por isso o cabeçalho é localizado por varredura (R3), nunca por posição fixa.
- **Alternatives considered**:
  - *Parser próprio com `zip` + `quick-xml`*: zero dependência nova, mas reimplementa shared strings, inline strings, referências de célula e mesclagens — mais código e mais testes sem ganho.
  - *`calamine` ≥ 0.30 / 0.39*: duplica `zip` (2 e 4) e/ou eleva o MSRV acima do declarado.
  - *`umya-spreadsheet`*: orientado a escrita, muito mais pesado.
  - *Converter para CSV fora do app*: viola o Princípio VI e piora a experiência (SC-001).

## R2. Normalização de nomes e rótulos

- **Decision**: implementar em `listagens_cota/normalizacao.rs`, sem crate novo:
  - `dobrar_acentos`: tabela explícita para Latin-1 Supplement e Latin Extended-A (`á à â ã ä → a`, `ç → c`, `ñ → n`, `ß → ss`, `æ → ae`, `ø → o`, `œ → oe`, etc.), maiúsculas e minúsculas.
  - **Nome normalizado** (FR-009): dobrar acentos → minúsculas → remover apóstrofos (`'`, `’`, `` ` ``, `´`) **sem** inserir espaço (`D'Ávila` ≡ `Davila`) → hífens e demais pontuações viram espaço → aparar e colapsar espaços → remover as partículas de ligação `de`, `da`, `do`, `dos`, `das`, `e` (exceto se o nome só tiver partículas). A remoção de partículas foi acrescentada após a implementação: um bolsista real grafado com "do" no registro acadêmico e sem ele no Horizon não vinculava; com a regra, +1 vinculado e 0 homônimos novos.
  - **Rótulo normalizado** (cota/forma): dobrar acentos → minúsculas → colapsar espaços → aparar, **preservando** `<`, `>`, `=` e `≤` (necessários à faixa de renda). Uma variante "tokenizada" (pontuação → espaço) é usada para procurar marcadores na forma de ingresso.
  - **Sexo**: `M`/`masculino` → `M`; `F`/`feminino` → `F`; qualquer outro valor ou vazio → `N` ("não informado", FR-029).
- **Rationale**: regra determinística, auditável, coberta por testes de tabela; evita trazer `unicode-normalization` só para isso.
- **Alternatives considered**: NFD + remoção de marcas combinantes (`unicode-normalization`): mais geral, mas dependência nova para ganho marginal no domínio (nomes em português).

## R3. Leitura e validação dos arquivos

- **Decision**:
  - Aceitar apenas nomes que casem `^listagem_(\d{4})_([12])\.xlsx$` (sem diferenciar caixa na extensão); os demais são **ignorados e relatados** (FR-002). O período do **nome do arquivo** é a fonte de verdade.
  - Título: entre as linhas anteriores ao cabeçalho, procurar a que contenha `letivo` (normalizado) e extrair `(\d{4})\s*/\s*([12])`. Ausente → aviso; período diferente do nome → arquivo **rejeitado**. Aceita "Semestres letivo"/"Semestre letivo" e qualquer travessão (`-`, `–`, `—`).
  - Cabeçalho: varrer as 10 primeiras linhas e escolher a primeira cujas células normalizadas contenham as 8 colunas obrigatórias; mapear colunas **por nome** (a ordem pode mudar). Não encontrado → arquivo rejeitado com a lista de colunas ausentes (FR-003).
  - Dois arquivos do mesmo período na mesma importação → o segundo (ordem lexicográfica do caminho) é rejeitado como "período duplicado".
  - Linhas totalmente vazias são contadas como "vazia"; sem matrícula, sem nome, sem nascimento ou nascimento fora de `dd/mm/aaaa` válido → rejeitadas com motivo. O resumo traz contagens por motivo e números de linha (nunca valores).
- **Rationale**: cobre as variações reais observadas e os cenários US1-6/7 sem heurística frágil.

## R4. Consolidação por matrícula e agrupamento por pessoa

- **Decision**:
  - Consolidar por `matrícula`; registrar o conjunto de períodos; em divergência de qualquer campo entre períodos, prevalecem os valores do **período mais recente** (inclusive nascimento, que só existe em memória) (FR-005).
  - Agrupar matrículas por `(nome_normalizado, nascimento)` em memória (FR-010). Depois do agrupamento, o nascimento é descartado — **não é gravado nem como hash** (FR-004).
  - **Chave estável da pessoa**: ordenar os grupos por `(nome_normalizado, menor matrícula do grupo)` e numerar sequencialmente (`P000001`, …). Mesma entrada ⇒ mesmas chaves (FR-006/SC-003), sem derivar nada da data de nascimento.
  - **Minimização além do mínimo da FR-004**: o nome bruto da listagem **não** é persistido; só o nome normalizado (na pessoa). Nenhuma saída precisa do nome bruto da listagem (a revisão exibe o nome do bolsista vindo do Horizon).
- **Alternatives considered**: hash da data de nascimento para permitir reagrupar sem reimportar — vedado pela FR-004 e pela Clarificação Q2.

## R5. Classificação cotista / não cotista / não informado e divergência (FR-015, FR-016)

- **Decision** (rótulos normalizados conforme R2):
  - `cota_vazia` = `Desc_Cota` em branco → **não informado**.
  - `cota_sem_reserva` = cota ∈ {`nao possui`, `ampla concorrencia`}.
  - `forma_ampla` = forma contém `ampla concorrencia` **ou** é igual a `nao possui` (Clarificação Q5).
  - **Cotista** ⇔ `¬cota_vazia ∧ ¬cota_sem_reserva ∧ ¬forma_ampla`; **não cotista** nos demais casos com cota preenchida.
  - **Divergência Cota × Forma** ⇔ (`cota de reserva` ∧ `forma_ampla`) ∨ (`cota_sem_reserva` ∧ `forma de ação afirmativa`, R6). Cota em branco nunca diverge (é "não informado").
- **Rationale**: tradução literal das Clarificações Q1/Q5; tudo em `regras.rs` com testes de tabela (SC-009).

## R6. Formas de ingresso: classe e rótulo canônico (decisão aberta nº 2)

- **Decision**: cada forma recebe exatamente uma classe, nesta ordem:
  1. **Ampla concorrência / sem cota**: contém `ampla concorrencia` ou é `nao possui`.
  2. **Ação afirmativa**: a forma tokenizada contém algum marcador — `acao afirma` (cobre a grafia real "Afirmariva"), `ppi`, `escola publica`, `esc publ`, `renda`, `deficiencia`, `quilombola`, ou os tokens isolados `cd`/`pcd`.
  3. **Neutra**: demais (decide `Desc_Cota`, Clarificação Q5). Formas novas e desconhecidas caem aqui **e** são listadas no resumo da importação como "formas não catalogadas" (rótulos categóricos, sem dado pessoal), para revisão da regra.
- **Conjunto derivado dos dados reais (44 rótulos distintos)** — fixado como tabela de teste em `regras.rs`:
  - *Ampla (3)*: `Ampla Concorrência`; `M9 - Enem - Ampla Concorrência`; `Pós-Graduação - Ampla Concorrência`.
  - *Ação afirmativa (33)*: `M1`…`M8 - Enem - …` (8 modalidades com Esc. Públ./Renda/PPI/CD); `PS - Ação Afirmativa 1|2 - PPI|OE|EP|… [- CD]` e as grafias `PS -Ação Afirmariva 1|2 - PCD|Q` (inclui variantes com espaço duplo); `Pós-Graduação - PPI`; `Pós-Graduação - CD`; `SISU - PPI e escola pública`; `SISU - PPI, renda e escola pública`; `SISU - Escola  pública`; `SISU - Renda e escola pública`; `SISU - Deficiência e escola pública`; `SISU - Deficiência, renda e escola pública`; `SISU - Quilombola, renda e escola pública`.
  - *Neutra (8)*: `Transferência Interna`; `Transferência Externa`; `Transferência Externa Ex-Ofício`; `Portador de Diploma (Novo Curso)`; `Análise de Currículo`; `Graduação - Intercampi`; `Professores da Rede Pública`; `Aluno Intercambista`.
- **Rótulo canônico para exibição** (FR-018, US3-5): chave = rótulo normalizado com espaços colapsados, espaçamento uniforme em torno de `-` e a correção ortográfica fixa `afirmariva → afirmativa`; texto exibido = a variante bruta de menor ordem lexicográfica dentre as que compartilham a chave, com espaços colapsados e a mesma correção. Ex.: `PS - Ação Afirmativa 2  - PPI` e `PS - Ação Afirmativa 2 - PPI` viram uma linha só.
- **Alternatives considered**: lista fechada de rótulos (enumeração exata) — quebra silenciosamente na próxima listagem; marcadores + lista de teste + aviso de forma não catalogada dão o mesmo determinismo com robustez.

## R7. Macrocategorias de cota (FR-017)

- **Decision**: para cotas de reserva (preenchidas e fora de `cota_sem_reserva`), predicados sobre o rótulo normalizado e precedência fixa:
  1. **PcD**: contém `deficiencia`.
  2. **PPI**: contém `preto`, `pardo`, `indigena`, `ppiieo` ou `quilombola` (Clarificação Q6).
  3. **Escola Pública + renda**: contém `escola publica`/`esc publ` **e** `renda` seguido de `<=`/`≤` (faixa até o limite: "≤ 1,5 SM", "≤ 1 salário-mínimo").
  4. **Escola Pública**: contém `escola publica`/`esc publ` (inclui "renda > 1,5 SM", "sem comprovação renda", "independentemente de renda").
  5. **Outras**: demais (ex.: "Servidor da Rede Federal…").
- **Tabela de teste com os 23 rótulos de reserva reais**: 8 → PcD (todas as variações "com deficiência", "Candidato com deficiência", "P2027/2023 - 2 … pessoas com deficiência"); 9 → PPI (variações "autodeclarado preto, pardo ou indígena" sem deficiência, `PPIIEO`, `P2027/2023 - 3/4/7/8`); 2 → EP + renda (`… renda <= 1,5 SM por pessoa`, `P2027/2023 - 5`); 3 → EP (`renda > 1,5 SM`, `sem comprovação renda`, `P2027/2023 - 1`); 1 → Outras (`Servidor da Rede Federal…`).
- **Rationale**: precedência da Clarificação Q5 da spec; garante uma e só uma categoria; rótulos brutos nunca saem do núcleo (FR-018).

## R8. Períodos, datas e escolha da matrícula (decisão aberta nº 3)

- **Decision (confirmada)**:
  - Semestre 1 = **01/01 a 31/07**; semestre 2 = **01/08 a 31/12** do ano. Ordem do período: `ano × 2 + (semestre − 1)`.
  - Datas das bolsas vêm de `hv2_advisorships` (`start_date`/`end_date`, formato `AAAA-MM-DD hh:mm:ss.ffffff`; usa-se o prefixo `AAAA-MM-DD`). Texto inválido = ausente.
  - Bolsa **sem término = em curso** até `hoje`; **sem início** = intervalo aberto à esquerda (sobreposição só pelo término). `hoje` é **parâmetro** das funções de domínio (o comando passa a data local), o que torna os testes determinísticos.
  - Sobreposição: `inicio_bolsa ≤ fim_periodo ∧ fim_bolsa ≥ inicio_periodo`.
  - **Bolsa anterior aos períodos importados**: nenhuma candidata **e** toda bolsa tem término explícito anterior a `01/01` ou `01/08` do primeiro período importado (bolsa em curso nunca é anterior).
  - **Matrícula considerada** (FR-013): bolsas ordenadas por início desc (sem início = mais antiga), depois término desc, depois id desc; vale a primeira bolsa que se sobrepõe a algum período de alguma matrícula da pessoa. Entre matrículas sobrepostas: maior período sobreposto, depois mais períodos sobrepostos, depois menor código de matrícula. Sem sobreposição: matrícula com período mais recente, empate → menor código.
- **Rationale**: confirma o mapeamento proposto; desempates explícitos tornam o resultado reprodutível (SC-004).

## R9. Bolsistas e tipo de bolsa (FR-009, FR-019)

- **Decision**:
  - Fonte: itens do JSON `hv2_advisorships.advisorships` com `fellowship` objeto. Campos usados: `id`, `person_id`, `person_name`, `status`, `start_date`, `end_date`, `fellowship.name`, `fellowship.value`, `fellowship.sponsor_name` (estrutura conferida no pacote canônico; nenhum valor pessoal copiado).
  - **Extração única e compartilhada**: `bolsistas::extrair_bolsistas(iniciativas: impl Iterator<Item = serde_json::Value>)` recebe objetos de iniciativa com a lista `advisorships` (array JSON ou texto JSON, como gravado em `hv2_advisorships.advisorships`). Duas entradas finas a alimentam: `bolsistas_do_banco(conn)` (lê `hv2_advisorships`, usada pela aplicação) e `bolsistas_de_json(bytes)` (array de iniciativas, ex.: `exports/advisorships_canonical.json`, usada pela verificação SC-010). O formato dos itens é o mesmo nas duas fontes (conferido: chaves de `fellowship` = `id`, `name`, `description`, `value`, `sponsor_name`), então não há regra duplicada.
  - Itens deduplicados por `id`; itens com bolsa e `person_id` nulo ficam fora e são contados como aviso na cobertura ("orientações com bolsa sem identificação do estudante").
  - Bolsista = `person_id` distinto; inclui canceladas e voluntárias (Clarificação Q4). Se um `person_id` tiver mais de um nome normalizado, os candidatos são a **união** das pessoas de todos os seus nomes (sem palpite: 2+ ⇒ ambíguo).
  - **Remunerada** ⇔ alguma bolsa com `value > 0` e `sponsor_name` normalizado ≠ `voluntario`; **voluntária** = as demais. Os recortes formam uma **partição** de "todas" — fato usado pela supressão (R10).
- **Rationale**: o cruzamento **não é persistido** (recalculado por consulta, < 200 ms): reimportar o Horizon v2 ou as listagens nunca deixa vínculos obsoletos, e "Limpar" só precisa apagar `lc_*`.
- **Alternatives considered**: tabela `lc_vinculos` materializada — exigiria invalidação ao reimportar o Horizon v2 (fora do controle desta feature) e persistiria mais dado sensível derivado.

## R10. Supressão de células pequenas com supressão complementar (decisão aberta nº 1)

- **Decision**: algoritmo determinístico em `supressao.rs`, aplicado **conjuntamente aos 3 recortes** (todas, remunerada, voluntária), com auditoria obrigatória antes de qualquer resposta.
  - **Células** (por recorte): T1 = classe {cotista, não cotista, não informado} × sexo {F, M, não informado} com totais de linha, de coluna e geral; T2 = macrocategoria {PcD, PPI, EP + renda, EP, Outras} × sexo com totais de linha — seus totais de coluna e geral **são as mesmas células** de T1 (linha "cotista"), não cópias; T3 = forma canônica (linhas = formas presentes no recorte "todas", 0 nos demais) com total ≡ total geral de T1; D = divergência Cota × Forma.
  - **Equações públicas**: cada total = soma das suas partes (linhas, colunas, T2→T1, T3→T1) e, para toda célula, `todas = remunerada + voluntária` (partição da R9). Sem esta última, um valor suprimido em "remunerada" seria obtido por `todas − voluntária` trocando o filtro.
  - **Fixas (sempre publicadas)**: o total geral de T1 de cada recorte (= "vinculados" da cobertura, necessário à SC-005). **Zeros** são publicados como `0` (não identificam ninguém) e nunca servem de complemento.
  - **Primária**: `1 ≤ valor < L` (limiar `L`, padrão 5) → exibida "< 5".
  - **Complementar**: enquanto houver equação com exatamente uma célula suprimida, ou célula exposta pela auditoria, suprimir, na equação afetada, a célula publicada, não fixa e não nula de **menor valor** (empate: ordem canônica recorte → tabela → linha → coluna). Exibida como "x" (legenda: "suprimido para impedir dedução"). Se a equação não tiver candidato, todas as células internas daquela tabela são retidas em todos os recortes ("dados insuficientes").
  - **Auditoria** (repetida a cada inclusão, até ponto fixo; a resposta só sai se passar):
    1. *Posto*: eliminação gaussiana exata (frações `i128`) sobre o sistema com os valores publicados substituídos; nenhuma célula suprimida pode ser combinação linear das equações (pega os casos de "ponte" entre ciclos, que a regra de "duas por linha" não pega).
    2. *Limites*: propagação de intervalos até ponto fixo, com o que o público sabe — primária ∈ [1, L−1], complementar ∈ [L, total geral], publicada = valor. Se `min = max` para alguma célula suprimida (ex.: duas primárias somando 2), ela está exposta.
  - Termina sempre (o conjunto suprimido só cresce e é finito). Se todas as células internas de T1 de um recorte ficarem suprimidas, a visão mostra "dados insuficientes para exibição" sem números (edge case da spec).
  - **Fora da supressão**: os totais de cobertura (vinculados, ambíguos, bolsa anterior, sem correspondência) — não cruzam atributo sensível e a lista nominal correspondente já é restrita à área autenticada.
- **Testes**: casos dirigidos (uma primária por linha; diferenciação entre recortes; ponte entre ciclos; duas primárias somando 2; tudo pequeno ⇒ insuficiente) e um teste de **força bruta** em tabelas pequenas geradas por semente fixa: enumera todas as soluções inteiras compatíveis com o publicado e confirma que cada célula suprimida admite ≥ 2 valores.
- **Rationale**: atende "não recuperável por subtração" (FR-021/SC-006) com prova verificável, sem crate de programação linear; tabelas minúsculas tornam o custo irrelevante.
- **Alternatives considered**: (a) só "≥ 2 suprimidas por linha/coluna" — falha em pontes e na diferenciação entre filtros; (b) solver LP (`microlp`/`minilp`) — dependência nova e MSRV 1.86; a propagação + posto cobre os ataques por subtração exigidos; (c) mesmo marcador para primária e complementar — o texto "< N" é exigido pela spec e a auditoria já considera os limites revelados pelos marcadores distintos.

## R11. Limiar configurável

- **Decision**: constante `LIMIAR_PADRAO: u32 = 5`; as funções de domínio recebem `limiar`; o comando aceita `limiar: Option<u32>` e aplica `max(5, limiar)` — pode ser elevado, nunca reduzido abaixo de 5.
- **Rationale**: cumpre "configurável (padrão 5)" sem permitir desligar a proteção.

## R12. Fixtures sintéticas (decisão aberta nº 4, parte CI)

- **Decision**: os testes **geram** as planilhas em diretório temporário com `fixtures::escrever_listagem_sintetica(caminho, titulo, linhas)`, escrita com o `zip` já existente (partes OOXML mínimas, células `inlineStr`), reproduzindo o leiaute real (título na linha 1, linha 2 vazia, cabeçalho na 3). Nomes fictícios apenas (ex.: "Ana Teste Um").
- **Rationale**: o `.gitignore` atual já ignora `listagem_*.xlsx` em qualquer pasta — um binário de fixture com esse nome não seria versionado; gerar no teste evita binários no repositório e mantém o caso legível no código. O helper é `pub` + `#[doc(hidden)]` (precedente: `write_synthetic_egressos_dados_repo`) para servir também aos testes de integração.

## R13. Verificação SC-010 com dados reais (decisão aberta nº 4, parte local)

- **Decision**: `src-tauri/tests/listagens_cota_dados_reais.rs`, teste `#[ignore]`, executado só com `cargo test --test listagens_cota_dados_reais -- --ignored`.
  - Entradas por variável de ambiente: `RH_LISTAGENS_DIR` (padrão `../dados-locais/listagens` relativo a `CARGO_MANIFEST_DIR`) e **uma** fonte de bolsistas:
    - `RH_ADVISORSHIPS_JSON` — array de iniciativas com `advisorships` (padrão: `../exports/advisorships_canonical.json`), lido por `bolsistas_de_json`; **ou**
    - `RH_HORIZON_V2_PACKAGE` — ZIP canônico do Horizon v2, importado com `import::import_horizon_v2_archive` em banco temporário e lido por `bolsistas_do_banco`.
    - Se ambas estiverem definidas, o teste falha pedindo uma só (evita comparar a fonte errada).
  - **Os números da SC-010 estão atrelados a `exports/advisorships_canonical.json` deste repositório** (export canônico legado: 183 iniciativas; conferido nesta fase, só agregados: 483 orientações com bolsa, 483 ids distintos, **365 pessoas**, 76 canceladas, 0 sem `person_id`). Com essa fonte, as asserções exatas da SC-010 são obrigatórias. Com outra fonte (outro pacote Horizon v2), o teste executa e imprime os agregados, mas só verifica invariantes (soma da cobertura = total; cotistas = soma das macrocategorias; 0 ambíguos vinculados) — **a SC-010 é uma linha de base de regressão para essa entrada específica, não uma verdade universal**.
  - Rodado explicitamente e sem os dados ⇒ **falha** com mensagem clara (opt-in não passa em silêncio); no CI nunca roda (não usa `--ignored`).
  - Compara apenas agregados **antes** da supressão (função de domínio `agregados_brutos`) com os números da SC-010; mensagens de falha mostram só contagens.
- **Achado**: outros pacotes canônicos encontrados localmente produzem 627/444, 551/411 e 545/407 orientações com bolsa/pessoas; apenas `exports/advisorships_canonical.json` reproduz os 483/365 da spec — por isso ele é a fonte padrão da verificação.

## R14. Exclusão das tabelas `lc_*` de todos os canais de saída (decisão aberta nº 6)

| Caminho | Situação atual | Medida | Teste que prova |
|---------|----------------|--------|-----------------|
| `registry.rs` (`ENTITIES`, `HORIZON_V2_ENTITIES`, `SRC_ENTITIES`, `exported()`, `by_*_route`) | Base do CRUD genérico, do export e dos gráficos personalizados | Nova seção `LISTAGENS_COTA_ENTITIES` (`exported: false`), separada; nenhum `by_*_route` a resolve | `registry.rs`: rotas `lc_*` falham em `by_route`, `by_horizon_v2_route`, `by_src_route`; não aparecem em `exported()`/`horizon_v2_exported()` |
| `crud.rs` (comandos genéricos) | Resolve via `by_route` | Nada a mudar (falha por construção) | Coberto pelo teste acima |
| `analytics.rs` (`load_records_for_scope_entity`, gráficos personalizados) | Escopos fixos via registry; escopo desconhecido → erro | Nada a mudar; não criar escopo novo | `analytics.rs`: `create_custom_chart` com escopo `listagens-cota`/entidade `lc_matriculas` não gera seção |
| `ai_chatbot.rs` (`build_workspace_context`, `VALID_SCOPES`) | Listas explícitas de tabelas por escopo | Não adicionar escopo nem tabela | `ai_chatbot.rs`: com `lc_*` populadas com valores-sentinela, o contexto serializado de **todos** os `VALID_SCOPES` não contém sentinelas nem `lc_` |
| `export.rs` (`build_archive`, `build_horizon_v2_archive`) → `github_upload`/sync (034/038/039) | Usa `exported()` | Nada a mudar | `export.rs`: ZIPs gerados com e sem `lc_*` populadas são idênticos e sem sentinelas |
| `egressos_dados_domain.rs` (`export_files_in_memory`) → `egressos_dados_sync_upload` | Só `egressos_dados_*` | Nada a mudar | Teste de sentinela no conjunto exportado |
| **Snapshots** (`import::snapshot_with_prefix`, usados pelas importações Horizon, Horizon v2, SRC, Egressos, Egressos-Dados) | **Copiam o banco inteiro** (API de backup) — incluiriam `lc_*` | Após o backup, na cópia: `PRAGMA secure_delete=ON`, `DELETE` em `registry::listagens_cota_tables()`, `VACUUM` | `import.rs`: snapshot criado com `lc_*` populadas tem as tabelas vazias e o arquivo não contém os bytes-sentinela |
| Banco principal após "Limpar" | `DELETE` deixaria páginas livres com conteúdo | `secure_delete` na conexão + `VACUUM` após limpar | Teste: após `limpar`, contagens 0 e bytes-sentinela ausentes de `hub.db` |
| Git | `.gitignore` já tem `dados-locais/` e `listagem_*.xlsx` | Mantido | Quickstart: `git status --ignored` |

- **Rationale**: o único caminho que hoje vazaria dados é o snapshot; os demais já são por lista explícita, e os testes travam regressões futuras.

## R15. Pasta sugerida e seleção de arquivos

- **Decision**: o status informa `pasta_sugerida` = primeiro existente entre `<diretório atual>/dados-locais/listagens` e `<home>/dados-locais/listagens` (ou vazio). Importação aceita `caminhos` explícitos (pasta ou arquivos); sem caminhos, abre o diálogo nativo (`pick_folder` ou `pick_files` com filtro `.xlsx`, conforme `selecao`) **depois** do gate — exigência já verificada pelo teste `session_is_checked_before_any_file_dialog_or_user_file_read` em `commands.rs`.

## R16. Atomicidade e apagamento seguro

- **Decision**: todo o parse ocorre antes de abrir a transação; a gravação é uma transação única (`DELETE` das 4 tabelas + `INSERT`s); erro antes do `COMMIT` ⇒ base anterior intacta (FR-007). A conexão ETL liga `PRAGMA secure_delete = ON` antes de apagar. A importação **não** cria snapshot próprio (seria mais uma cópia de dado sensível) — a reimportação já é idempotente.

## R17. Decisões de política aceitas (confirmadas pelo coordenador em 2026-12-02)

- **Cobertura nunca suprimida**: vinculados, ambíguos, bolsa anterior, sem correspondência e % vinculado são exibidos exatos em todos os recortes (não cruzam atributo sensível; a lista nominal já é restrita à área autenticada). Ver R10.
- **Zeros publicados**: contagem 0 aparece como `0` e nunca é usada como célula complementar. Ver R10.
- **Limiar só pode subir**: limiar efetivo = `max(5, limiar)`; não há como reduzi-lo abaixo de 5. Ver R11.
- **`person_id` nulo excluído com aviso**: orientações com bolsa sem `person_id` ficam fora do universo de bolsistas e são contadas em `cobertura.orientacoes_sem_person_id`. Ver R9.
