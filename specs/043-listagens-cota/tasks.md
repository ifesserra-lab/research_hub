# Tasks: Bolsistas × Cota × Sexo a partir das Listagens de Matrícula

**Input**: Documentos de design em `/specs/043-listagens-cota/` (`plan.md`, `spec.md`, `research.md` R1–R17, `data-model.md`, `contracts/ipc-commands.md`, `contracts/frontend-routes.md`, `quickstart.md`)
**Branch**: `043-listagens-cota`
**Prerequisites**: `plan.md`, `spec.md` (obrigatórios); `research.md`, `data-model.md`, `contracts/`, `quickstart.md` (todos finais)
**Tests**: OBRIGATÓRIOS (Constituição Princípios I e III; `AGENTS.md`). Para cada unidade de comportamento há uma tarefa de teste **vermelho** que precede a tarefa de implementação. Em Rust, o teste é escrito no próprio módulo (`#[cfg(test)]`) ou em `src-tauri/tests/`, com a assinatura mínima do item testado criada como *stub* (`todo!()`) apenas para compilar; o teste DEVE falhar antes da implementação. Testes Vitest ficam em `frontend/tests/unit/`.

## Format: `- [ ] [TaskID] [P?] [Story?] Descrição com caminho de arquivo`

- **[P]**: pode rodar em paralelo (arquivos diferentes, sem dependência de tarefa incompleta)
- **[Story]**: história de usuário (`[US1]`…`[US5]`); Setup, Foundational e Polish não têm rótulo
- Comandos `cargo` rodam em `src-tauri/`; comandos `npm` rodam em `frontend/`
- **Privacidade (todas as tarefas)**: testes usam só nomes fictícios (ex.: "Ana Teste Um") e planilhas sintéticas geradas em tempo de teste; nunca copiar nomes, matrículas, datas ou planilhas reais para código, logs, mensagens de teste ou commits.

## Path Conventions

- Núcleo Rust: `src-tauri/src/listagens_cota/` (novo módulo de domínio), `src-tauri/src/{registry,db,import,commands,lib,export,ai_chatbot,analytics}.rs`
- Migração: `src-tauri/migrations/009_listagens_cota.sql`
- Testes de integração: `src-tauri/tests/listagens_cota.rs`, `src-tauri/tests/listagens_cota_dados_reais.rs`
- Front-end: `frontend/src/{services/api.js,components/,layouts/,pages/egressos-dados/}`, testes em `frontend/tests/unit/`

---

## Phase 1: Setup (Infraestrutura compartilhada)

**Purpose**: dependência, esquema SQLite, registro de entidades e esqueleto do módulo.

- [X] T001 Adicionar `calamine = "=0.26.1"` (pinado com `=`, sem features opcionais) a `[dependencies]` em `src-tauri/Cargo.toml` (R1) e rodar `cd src-tauri && cargo fetch && cargo build --offline`; conferir que `Cargo.lock` reutiliza `zip 2.4.2` (nenhum segundo `zip` adicionado). Aceite: `cargo build` compila.
- [X] T002 [P] Teste VERMELHO em `src-tauri/src/db.rs` (módulo de testes): ajustar o teste de contagem de tabelas de 40 para 44, e criar `listagens_cota_schema_has_no_birth_columns` que afirma (via `PRAGMA table_info`) que as tabelas `lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos` existem, que `lc_arquivos` tem `UNIQUE(ano, semestre)` e `CHECK (semestre IN (1,2))`, que `lc_matriculas.sexo` aceita só `'F'|'M'|'N'`, que `PRAGMA user_version = 9`, e que nenhuma coluna `lc_*` casa `nascimento`/`birth*`/`data_nasc*`. Aceite: `cargo test db::` falha.
- [X] T003 Criar `src-tauri/migrations/009_listagens_cota.sql` com o DDL exato de `data-model.md §1` (4 tabelas, índices `idx_lc_pessoas_nome` e `idx_lc_matriculas_pessoa`, `lc_matricula_periodos` `WITHOUT ROWID`, `ON DELETE CASCADE`) e registrá-lo como 9ª entrada de `MIGRATIONS` em `src-tauri/src/db.rs` (`user_version` 9). Aceite: testes de T002 passam e o teste de migrações idempotentes existente continua verde (`cargo test db::`).
- [X] T004 [P] Teste VERMELHO em `src-tauri/src/registry.rs` (módulo de testes): (a) `by_route`, `by_horizon_v2_route` e `by_src_route` falham para `lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`; (b) nenhuma tabela `lc_*` aparece em `exported()` nem `horizon_v2_exported()`; (c) `listagens_cota_tables()` devolve exatamente as 4 tabelas, todas com `exported: false`. Aceite: `cargo test registry::` falha (R14, FR-027).
- [X] T005 Em `src-tauri/src/registry.rs` declarar a seção `pub const LISTAGENS_COTA_ENTITIES: &[EntityDef]` (4 entidades, `exported: false`, sem `by_*_route` que as resolva) e `pub fn listagens_cota_tables() -> impl Iterator<Item = &'static str>`. Aceite: `cargo test registry::` verde.
- [X] T006 Criar o esqueleto do módulo: `src-tauri/src/listagens_cota/mod.rs` (constante `LIMIAR_PADRAO: u32 = 5` e `pub fn limiar_efetivo(pedido: Option<u32>) -> u32` = `max(5, pedido.unwrap_or(5))`, R11, com teste unitário `limiar_nunca_abaixo_de_5` escrito antes) e arquivos vazios `normalizacao.rs`, `xlsx.rs`, `importacao.rs`, `regras.rs`, `bolsistas.rs`, `cruzamento.rs`, `agregacao.rs`, `supressao.rs`, `fixtures.rs` declarados em `mod.rs`; adicionar `pub mod listagens_cota;` em `src-tauri/src/lib.rs`. Aceite: `cargo test listagens_cota::tests::limiar_nunca_abaixo_de_5` verde e `cargo build` compila.

**Checkpoint**: banco com 44 tabelas, registry sem exposição de `lc_*`, módulo compilando.

---

## Phase 2: Foundational (Pré-requisitos bloqueantes)

**Purpose**: normalização, período, gerador de xlsx sintético e leitor `calamine`; bloqueiam todas as histórias.

- [X] T007 Teste VERMELHO em `src-tauri/src/listagens_cota/normalizacao.rs` (módulo de testes, tabelas de casos): `dobrar_acentos` (`á à â ã ä → a`, `ç → c`, `ñ → n`, `ß → ss`, `æ → ae`, `ø → o`, `œ → oe`, maiúsculas e minúsculas); `nome_normalizado` (acentos dobrados → minúsculas → apóstrofos `'` `’` `` ` `` `´` removidos SEM espaço: `D'Ávila` ≡ `Davila` → hífens e pontuação viram espaço → aparar e colapsar espaços; `"JOSE DA CONCEICAO "` ≡ `"José da Conceição"`); `rotulo_normalizado` (acentos dobrados, minúsculas, espaços colapsados, preserva `<`, `>`, `=`, `≤`); `rotulo_tokenizado` (pontuação → espaço); `normalizar_sexo` (`M`/`masculino` → `M`; `F`/`feminino` → `F`; outro ou vazio → `N`). Aceite: `cargo test listagens_cota::normalizacao` falha (R2, FR-009, FR-029).
- [X] T008 Implementar em `src-tauri/src/listagens_cota/normalizacao.rs` `dobrar_acentos`, `nome_normalizado`, `rotulo_normalizado`, `rotulo_tokenizado`, `normalizar_sexo` (enum `Sexo { F, M, N }` com `as_str()`/`from_str`), sem crate novo. Aceite: `cargo test listagens_cota::normalizacao` verde.
- [X] T009 Teste VERMELHO em `src-tauri/src/listagens_cota/mod.rs`: `Periodo { ano: i32, semestre: u8 }` com `ordem() = ano*2 + (semestre-1)`, `inicio()` (01/01 ou 01/08), `fim()` (31/07 ou 31/12), `from_ordem`, `rotulo()` (`"2024/1"`); semestre fora de 1..=2 é erro (R8). Aceite: `cargo test listagens_cota::tests::periodo` falha.
- [X] T010 Implementar `Periodo` (e um tipo `Data { ano, mes, dia }` com comparação, `from_iso_prefix("AAAA-MM-DD hh:mm:ss.ffffff") -> Option<Data>`, texto inválido = `None`) em `src-tauri/src/listagens_cota/mod.rs`. Aceite: `cargo test listagens_cota::tests::periodo` e `...::tests::data` verdes.
- [X] T011 Teste VERMELHO em `src-tauri/src/listagens_cota/fixtures.rs`: `escrever_listagem_sintetica(caminho: &Path, titulo: Option<&str>, linhas: &[LinhaSintetica]) -> io::Result<()>` gera um `.xlsx` mínimo (ZIP via crate `zip` já existente; partes OOXML mínimas `[Content_Types].xml`, `_rels/.rels`, `xl/workbook.xml`, `xl/_rels/workbook.xml.rels`, `xl/worksheets/sheet1.xml`; células `inlineStr`) com leiaute real: título na linha 1 (mesclada), linha 2 vazia, cabeçalho na linha 3 com as 8 colunas `Matrícula`, `Nome`, `Curso`, `Situação Matrícula`, `Sexo`, `Nascimento` (texto `dd/mm/aaaa`), `Desc_Forma_Ingresso_Matricula`, `Desc_Cota`. O teste abre o arquivo gerado direto com `calamine::open_workbook::<Xlsx<_>>` e confere título, linha de cabeçalho e nº de linhas. Aceite: `cargo test listagens_cota::fixtures` falha (R12).
- [X] T012 Implementar `escrever_listagem_sintetica` e `LinhaSintetica` (campos `matricula, nome, curso, situacao, sexo, nascimento, forma, cota: Option<&str>`) em `src-tauri/src/listagens_cota/fixtures.rs`, `pub` + `#[doc(hidden)]` (precedente `write_synthetic_egressos_dados_repo`), com opções para variar posição do cabeçalho, ordem/omissão de colunas e título ausente. Aceite: `cargo test listagens_cota::fixtures` verde.
- [X] T013 Teste VERMELHO em `src-tauri/src/listagens_cota/xlsx.rs` usando `fixtures`: `ler_listagem(caminho) -> Result<ArquivoLido, ErroLeitura>` onde `ArquivoLido { titulo: Option<String>, periodo_do_titulo: Option<Periodo>, linhas: Vec<LinhaCrua> }` e `LinhaCrua { linha: usize, matricula, nome, curso, situacao, sexo, nascimento, forma, cota: Option<String> }` (strings brutas; validação fica em `importacao.rs`). Casos: cabeçalho na linha 3; cabeçalho em outra linha dentre as 10 primeiras; colunas em ordem diferente (mapeadas por nome normalizado); título extraído da linha que contém `letivo` (aceita "Semestre letivo"/"Semestres letivo" e travessões `-`, `–`, `—`; regex `(\d{4})\s*/\s*([12])`); título ausente → `titulo: None` sem erro; coluna obrigatória faltando → `ErroLeitura::ColunasAusentes(Vec<String>)` listando as faltantes; arquivo não-xlsx/corrompido → erro; `Desc_Cota` em branco → `None`; células de número/data convertidas a texto. Aceite: `cargo test listagens_cota::xlsx` falha (R1, R3, FR-003).
- [X] T014 Implementar `ler_listagem`, `ArquivoLido`, `LinhaCrua`, `ErroLeitura` em `src-tauri/src/listagens_cota/xlsx.rs` com `calamine` (somente leitor `Xlsx`; varredura do cabeçalho nas 10 primeiras linhas; mapeamento por nome via `normalizacao::rotulo_normalizado`). Aceite: `cargo test listagens_cota::xlsx` verde.

**Checkpoint**: leitura de planilhas sintéticas funcionando; histórias podem começar.

---

## Phase 3: User Story 1 - Importar listagens de matrícula de uma pasta local (Priority: P1) 🎯 MVP

**Goal**: importar `listagem_AAAA_S.xlsx` de uma pasta/arquivos, consolidar por matrícula, agrupar por pessoa em memória (sem nascimento persistido), gravar atomicamente e devolver resumo (FR-001–FR-008, FR-010, SC-001–SC-003).

**Independent Test**: importar 2 planilhas sintéticas, conferir o resumo e a ausência de nascimento no banco; reimportar e conferir que contagens e chaves `P…` não mudam.

### Testes e implementação (US1)

- [X] T015 [US1] Teste VERMELHO em `src-tauri/src/listagens_cota/importacao.rs`: `periodo_do_nome("listagem_2024_1.xlsx") -> Option<Periodo>` (regex `^listagem_(\d{4})_([12])\.xlsx$`, extensão sem diferenciar caixa); nomes fora do padrão (`listagem_2024_3.xlsx`, `dados.xlsx`, `.csv`) → `None`; `classificar_arquivos(caminhos)` separa candidatos de `arquivos_ignorados` (com motivo); dois arquivos do mesmo período → o segundo em ordem lexicográfica do caminho vira rejeitado "período duplicado"; `validar_titulo(periodo_nome, ArquivoLido)`: título ausente → aviso; período do título ≠ nome → rejeitado; o nome manda. Aceite: `cargo test listagens_cota::importacao::nomes` falha (R3, FR-002, US1-6/7).
- [X] T016 [US1] Implementar `periodo_do_nome`, `classificar_arquivos`, `validar_titulo` e as structs `ArquivoResumo`, `ArquivoRejeitado`, `ArquivoIgnorado` (campos de `data-model.md §3.2`, serde snake_case) em `src-tauri/src/listagens_cota/importacao.rs`. Aceite: `cargo test listagens_cota::importacao::nomes` verde.
- [X] T017 [US1] Teste VERMELHO em `src-tauri/src/listagens_cota/importacao.rs`: `validar_linha(LinhaCrua) -> Result<LinhaBruta, MotivoRejeicao>` — `LinhaBruta` conforme `data-model.md §2.1` (nascimento `(u16,u8,u8)` só em memória). Rejeita com motivo: linha vazia, sem matrícula, sem nome, sem nascimento, nascimento fora de `dd/mm/aaaa` válido (ex.: `31/02/2000`, `2000-01-01`); `Desc_Cota` em branco → `cota: None`; sexo via `normalizar_sexo`. `agregar_rejeicoes` produz `rejeicoes_por_motivo` com contagem e apenas números de linha de exemplo (nunca valores). Aceite: `cargo test listagens_cota::importacao::linhas` falha (R3, FR-008).
- [X] T018 [US1] Implementar `validar_linha`, `MotivoRejeicao`, `LinhaBruta`, `agregar_rejeicoes` em `src-tauri/src/listagens_cota/importacao.rs`. Aceite: `cargo test listagens_cota::importacao::linhas` verde.
- [X] T019 [US1] Teste VERMELHO em `src-tauri/src/listagens_cota/importacao.rs`: `consolidar_por_matricula(Vec<LinhaBruta>) -> Vec<MatriculaConsolidada>` — mesma matrícula em 3 períodos vira 1 registro com `periodos: BTreeSet<i32>` de 3 ordens; divergência de curso/situação/sexo/forma/cota/nascimento prevalece a do período mais recente (inclusive a cota passar a `None`); períodos fora de ordem de entrada dão o mesmo resultado. Aceite: `cargo test listagens_cota::importacao::consolidacao` falha (R4, FR-005, US1-2).
- [X] T020 [US1] Implementar `consolidar_por_matricula` e `MatriculaConsolidada` em `src-tauri/src/listagens_cota/importacao.rs`. Aceite: `cargo test listagens_cota::importacao::consolidacao` verde.
- [X] T021 [US1] Teste VERMELHO em `src-tauri/src/listagens_cota/importacao.rs`: `agrupar_pessoas(Vec<MatriculaConsolidada>) -> Vec<PessoaAgrupada>` — mesmo nome normalizado + mesmo nascimento = 1 pessoa (2 matrículas, US1-4); mesmo nome normalizado + nascimentos diferentes = 2 pessoas (homônimos, US1-3); `"JOSE DA CONCEICAO "` e `"José da Conceição"` com mesmo nascimento = 1 pessoa; chaves `P000001`… atribuídas ordenando por `(nome_normalizado, menor matrícula do grupo)`, idênticas ao rodar duas vezes e com entrada embaralhada; `PessoaAgrupada` não possui campo de nascimento nem nome bruto. Aceite: `cargo test listagens_cota::importacao::agrupamento` falha (R4, FR-004, FR-006, FR-010).
- [X] T022 [US1] Implementar `agrupar_pessoas`/`PessoaAgrupada` em `src-tauri/src/listagens_cota/importacao.rs` (nascimento usado só como chave de agrupamento em memória e descartado). Aceite: `cargo test listagens_cota::importacao::agrupamento` verde.
- [X] T023 [US1] Teste VERMELHO em `src-tauri/src/listagens_cota/importacao.rs` (SQLite em memória/`tempfile`): `gravar(conn, &PlanoImportacao) -> Result<(), AppError>` executa, numa única transação, `DELETE` das 4 tabelas `registry::listagens_cota_tables()` + `INSERT`s com `PRAGMA secure_delete = ON` antes; reimportar substitui integralmente (sem duplicar); erro injetado no meio (ex.: `PlanoImportacao` com matrícula duplicada que viola PK) deixa a base anterior intacta (FR-007); `lc_matriculas` guarda `periodo_mais_recente` e `lc_matricula_periodos` os períodos; `lc_pessoas` guarda só `chave` + `nome_normalizado` (nenhum nome bruto). Aceite: `cargo test listagens_cota::importacao::gravacao` falha (R16, FR-006/FR-007).
- [X] T024 [US1] Implementar `gravar` e `PlanoImportacao` em `src-tauri/src/listagens_cota/importacao.rs`. Aceite: `cargo test listagens_cota::importacao::gravacao` verde.
- [X] T025 [US1] Teste de integração VERMELHO em `src-tauri/tests/listagens_cota.rs` (usa `fixtures::escrever_listagem_sintetica` em `tempfile::tempdir`, nomes fictícios): `importar(conn, &[pasta], progresso)` com 2 planilhas válidas + 1 arquivo fora do padrão + 1 com cabeçalho faltando + 1 com título de período divergente + 1 sem título; verificar `ListagensImportSummary` completo (`data-model.md §3.2`: lidos/rejeitados/ignorados/com aviso, linhas lidas/válidas/rejeitadas, `rejeicoes_por_motivo`, `matriculas_unicas`, `pessoas_agrupadas`, `periodos`, `formas_nao_catalogadas` (vazio nesta fase), `substituiu_anterior`, `importado_em`); reimportar 2× → contagens, chaves `P…` e conteúdo de `lc_*` idênticos (SC-003); pasta inexistente/vazia e "todos rejeitados" → `AppError::Validation` com base anterior preservada; eventos de progresso `lendo` → `consolidando` → `gravando` → `concluido`; nenhuma coluna/valor de nascimento em `lc_*` (varrer todas as colunas de texto). Aceite: `cargo test --test listagens_cota importacao` falha (US1-1…7, SC-001–SC-003).
- [X] T026 [US1] Implementar `pub fn importar(conn, caminhos: &[PathBuf], progresso: impl FnMut(Progresso)) -> Result<ListagensImportSummary, AppError>` em `src-tauri/src/listagens_cota/importacao.rs` (parse integral antes da transação; sem snapshot próprio, R16; pasta sem recursão; `formas_nao_catalogadas` preenchida depois pela US3) e reexportar a API em `mod.rs`. Aceite: `cargo test --test listagens_cota importacao` verde.
- [X] T027 [US1] Teste VERMELHO em `src-tauri/src/listagens_cota/mod.rs`: `status(conn, pasta_candidatas) -> ListagensStatusView` (`data-model.md §3.1`): vazio → `carregado: false`; após importar → `arquivos`, `total_matriculas`, `total_pessoas`, `periodos` ordenados; `pasta_sugerida` = primeira existente entre `<cwd>/dados-locais/listagens` e `<home>/dados-locais/listagens` (parâmetros injetáveis; `""` se nenhuma) e `pasta_sugerida_existe`; `horizon_v2_carregado` verdadeiro só se há orientações com bolsa em `hv2_advisorships`; `limiar_padrao = 5`. Aceite: `cargo test listagens_cota::tests::status` falha (R15, FR-001, FR-028).
- [X] T028 [US1] Implementar `status` e `ListagensStatusView` em `src-tauri/src/listagens_cota/mod.rs`. Aceite: `cargo test listagens_cota::tests::status` verde.
- [X] T029 [US1] Teste VERMELHO em `src-tauri/src/commands.rs` (padrão de `session_is_checked_before_any_file_dialog_or_user_file_read`): `listagens_cota_status` e `listagens_cota_import` chamam `state.require_egressos_dados_session()?` na PRIMEIRA linha, antes de diálogo, leitura de arquivo ou conexão; sem sessão → `AppError::OrgUnauthorized`; sem login local → `AppError::Unauthenticated`; `paths` ausente/vazio abre `pick_files` (filtro `xlsx`) se `selecao == "arquivos"`, senão `pick_folder` iniciando em `pasta_sugerida`; cancelar o diálogo → `Ok(None)`; evento `listagens-cota-import://progress` com `{ fase, arquivo, arquivos_feitos, arquivos_total }` (só nome do arquivo). Aceite: `cargo test commands::listagens` falha (contracts/ipc-commands §1–2, FR-022).
- [X] T030 [US1] Implementar `#[tauri::command(async)] listagens_cota_status` e `listagens_cota_import` em `src-tauri/src/commands.rs` (gate na 1ª linha; comando fino) e registrá-los em `generate_handler!` de `src-tauri/src/lib.rs`. Aceite: `cargo test commands::listagens` verde e `cargo build` compila.

**Checkpoint**: US1 funcional e testável sem front-end (importar, reimportar, status).

---

## Phase 4: User Story 2 - Cruzar bolsistas com cota e sexo, relatando cobertura (Priority: P1)

**Goal**: extrair bolsistas do Horizon v2, vinculá-los às pessoas `lc_*`, classificar cada um em exatamente uma situação e escolher a matrícula considerada (FR-009, FR-011–FR-014, SC-004, SC-005).

**Independent Test**: caso sintético com vinculado, sem correspondência, bolsa anterior, homônimo, pessoa com 2 matrículas e variações de acento/caixa/pontuação classificados 100% corretamente.

- [X] T031 [US2] Teste VERMELHO em `src-tauri/src/listagens_cota/bolsistas.rs`: `extrair_bolsistas(iniciativas: impl Iterator<Item = serde_json::Value>) -> ExtracaoBolsistas { bolsistas: Vec<Bolsista>, orientacoes_sem_person_id: usize }` com `Bolsa`/`Bolsista`/`TipoBolsa`/`FiltroTipoBolsa` de `data-model.md §2.3`. Casos: só itens com `fellowship` objeto; dedup por `id`; `person_id` nulo fora do universo e contado em `orientacoes_sem_person_id`; bolsista = `person_id` distinto (várias bolsas = 1); cancelada e voluntária contam (Q4); `Remunerada` ⇔ alguma bolsa `value > 0` ∧ `sponsor_name` normalizado ≠ `voluntario`, senão `Voluntaria`; `person_id` com 2 nomes normalizados → `nomes_normalizados` com união; `nome_exibicao` = primeiro `person_name` em ordem de id; `advisorships` aceito como array JSON ou texto JSON; `FiltroTipoBolsa::from_str("todas"|"remunerada"|"voluntaria")` e outro valor → erro de validação. Aceite: `cargo test listagens_cota::bolsistas::extracao` falha (R9, FR-009, FR-014, FR-019).
- [X] T032 [US2] Implementar `extrair_bolsistas` e tipos em `src-tauri/src/listagens_cota/bolsistas.rs`. Aceite: `cargo test listagens_cota::bolsistas::extracao` verde.
- [X] T033 [US2] Teste VERMELHO em `src-tauri/src/listagens_cota/bolsistas.rs`: `bolsistas_do_banco(conn)` lê `hv2_advisorships` (coluna `advisorships`) numa conexão com `hv2_advisorships` populada por JSON sintético e produz o mesmo resultado que `bolsistas_de_json(bytes)` (array de iniciativas) para a mesma entrada; banco sem linhas → vazio. Aceite: `cargo test listagens_cota::bolsistas::fontes` falha (R9, R13).
- [X] T034 [US2] Implementar `bolsistas_do_banco` e `bolsistas_de_json` (ambas finas, delegando a `extrair_bolsistas`) em `src-tauri/src/listagens_cota/bolsistas.rs`. Aceite: `cargo test listagens_cota::bolsistas::fontes` verde.
- [X] T035 [US2] Teste VERMELHO em `src-tauri/src/listagens_cota/cruzamento.rs`: `carregar_indice(conn) -> IndicePessoas` (pessoas `lc_*` por `nome_normalizado`, com matrículas, curso, períodos e `periodo_mais_recente`) e `cruzar(&[Bolsista], &IndicePessoas, primeiro_periodo: Periodo, hoje: Data) -> Vec<(person_id, SituacaoVinculo)>` com `SituacaoVinculo { Vinculado{pessoa_id, matricula_considerada, criterio: Contemporanea|MaisRecente}, Ambiguo{candidatos}, BolsaAnterior, SemCorrespondencia{possivel_variacao} }`. Casos de SC-004/US2 (nomes fictícios): vínculo com variação de acento/caixa/espaço/pontuação (US2-1); 0 candidatas com bolsa terminando no período coberto → `SemCorrespondencia`; 0 candidatas e TODAS as bolsas com término explícito anterior ao início do primeiro período importado → `BolsaAnterior` (bolsa em curso nunca é anterior, R8); 2+ pessoas → `Ambiguo` sem escolher (US2-4, FR-012); bolsista com 2 nomes ⇒ união dos candidatos; mesma matrícula em vários períodos não gera ambiguidade (US2-8); nomes só parecidos (mesmo 1º e último token) NÃO vinculam e só incrementam `possivel_variacao`. Aceite: `cargo test listagens_cota::cruzamento::situacao` falha (R8, FR-011, FR-012).
- [X] T036 [US2] Implementar `carregar_indice`, `cruzar`, `SituacaoVinculo` e `possivel_variacao` em `src-tauri/src/listagens_cota/cruzamento.rs` (sem persistir o cruzamento). Aceite: `cargo test listagens_cota::cruzamento::situacao` verde.
- [X] T037 [US2] Teste VERMELHO em `src-tauri/src/listagens_cota/cruzamento.rs`: escolha da matrícula (R8, FR-013) — pessoa com 2 matrículas (técnico 2024, graduação 2026) e bolsa de 2024 → matrícula de 2024 (`Contemporanea`, US2-5); bolsas avaliadas de início desc (sem início = mais antiga), depois término desc, depois id desc, vale a primeira com sobreposição `inicio_bolsa ≤ fim_periodo ∧ fim_bolsa ≥ inicio_periodo`; semestre 1 = 01/01–31/07, semestre 2 = 01/08–31/12; bolsa sem término = em curso até `hoje` (injetado); sem início = aberto à esquerda; entre matrículas sobrepostas: maior período sobreposto, depois mais períodos sobrepostos, depois menor código; sem sobreposição → matrícula de período mais recente, empate → menor código (`MaisRecente`, US2-6). Aceite: `cargo test listagens_cota::cruzamento::matricula` falha.
- [X] T038 [US2] Implementar a escolha da matrícula considerada em `src-tauri/src/listagens_cota/cruzamento.rs`. Aceite: `cargo test listagens_cota::cruzamento::matricula` verde.
- [X] T039 [US2] Teste VERMELHO em `src-tauri/src/listagens_cota/cruzamento.rs`: `calcular_cobertura(&resultados, orientacoes_sem_person_id) -> Cobertura { total_bolsistas, vinculados, ambiguos, bolsa_anterior, sem_correspondencia, percentual_vinculado (1 casa decimal), orientacoes_sem_person_id }` com invariante `vinculados + ambiguos + bolsa_anterior + sem_correspondencia == total_bolsistas` para os 3 `FiltroTipoBolsa` (SC-005, US2-7); total 0 → percentual 0,0 sem divisão por zero. Aceite: `cargo test listagens_cota::cruzamento::cobertura` falha.
- [X] T040 [US2] Implementar `calcular_cobertura` e `Cobertura` em `src-tauri/src/listagens_cota/cruzamento.rs`. Aceite: `cargo test listagens_cota::cruzamento::cobertura` verde.

**Checkpoint**: cruzamento determinístico e coberto por testes; cobertura soma o total.

---

## Phase 5: User Story 3 - Visualizar bolsistas × cota × sexo e forma de ingresso (Priority: P1)

**Goal**: regras de cotista/forma/macrocategoria, agregação nos 3 recortes e montagem da `CotaSexoView` exposta por `listagens_cota_get_view` (FR-015–FR-020, FR-028, FR-029, SC-009). A supressão (US4) é integrada na fase seguinte; **a view não deve ser liberada ao usuário sem a US4**.

**Independent Test**: com dados sintéticos conhecidos, totais de T1/T2/T3 coincidem com a contagem esperada, cobertura soma o total e o filtro altera os totais.

- [X] T041 [US3] Teste VERMELHO em `src-tauri/src/listagens_cota/regras.rs`: `classificar_cota(cota: Option<&str>, forma: &str) -> ClasseCota { Cotista, NaoCotista, NaoInformado }` e `divergencia(cota, forma) -> bool` (R5). Tabela de casos: cota em branco → `NaoInformado` (nunca diverge); `Não possui` e `Ampla Concorrência` → `NaoCotista`; cota de reserva + forma de ampla concorrência (ou `Não possui`) → `NaoCotista` com divergência (Q5, US3-2); cota de reserva + forma de ação afirmativa/neutra → `Cotista`; cota "sem reserva" + forma de ação afirmativa → `NaoCotista` com divergência; usar rótulos reais só como strings de tabela de teste. Aceite: `cargo test listagens_cota::regras::cota` falha (SC-009, FR-015, FR-016).
- [X] T042 [US3] Implementar `ClasseCota`, `classificar_cota`, `divergencia` em `src-tauri/src/listagens_cota/regras.rs`. Aceite: `cargo test listagens_cota::regras::cota` verde.
- [X] T043 [US3] Teste VERMELHO em `src-tauri/src/listagens_cota/regras.rs`: `classificar_forma(&str) -> ClasseForma { Ampla, AcaoAfirmativa, Neutra }` com a tabela dos 44 rótulos reais de R6 (3 Ampla, 33 Ação afirmativa incluindo a grafia "Afirmariva" e variantes com espaço duplo, 8 Neutra) e precedência Ampla → Ação afirmativa (marcadores `acao afirma`, `ppi`, `escola publica`, `esc publ`, `renda`, `deficiencia`, `quilombola`, tokens isolados `cd`/`pcd`) → Neutra; `forma_canonica(&[&str]) -> Vec<FormaCanonica{chave, rotulo_exibicao}>` unifica `PS - Ação Afirmativa 2  - PPI` e `PS - Ação Afirmativa 2 - PPI` (e `Afirmariva → afirmativa`) em uma só, exibindo a variante de menor ordem lexicográfica com espaços colapsados; `formas_nao_catalogadas` lista rótulos que caem em Neutra e não estão na lista conhecida. Aceite: `cargo test listagens_cota::regras::forma` falha (R6, US3-5).
- [X] T044 [US3] Implementar `ClasseForma`, `classificar_forma`, `FormaCanonica`, `forma_canonica`, `formas_nao_catalogadas` em `src-tauri/src/listagens_cota/regras.rs` e preencher `ListagensImportSummary.formas_nao_catalogadas` em `src-tauri/src/listagens_cota/importacao.rs` (ajustar o teste de integração de T025 para cobrir uma forma nova). Aceite: `cargo test listagens_cota::regras::forma` e `cargo test --test listagens_cota importacao` verdes.
- [X] T045 [US3] Teste VERMELHO em `src-tauri/src/listagens_cota/regras.rs`: `macrocategoria(cota) -> Macrocategoria { PcD, Ppi, EscolaPublicaRenda, EscolaPublica, Outras }` para cotas de reserva com a tabela dos 23 rótulos reais de R7 (8 PcD, 9 PPI incl. `PPIIEO`/`quilombola`, 2 EP+renda com `renda <= 1,5 SM`/`≤`, 3 EP incl. `renda > 1,5 SM` e `sem comprovação renda`, 1 Outras `Servidor da Rede Federal…`); precedência PcD → PPI → EP+renda → EP → Outras; cada rótulo cai em exatamente uma categoria. Aceite: `cargo test listagens_cota::regras::macro` falha (R7, FR-017).
- [X] T046 [US3] Implementar `Macrocategoria` e `macrocategoria` em `src-tauri/src/listagens_cota/regras.rs`. Aceite: `cargo test listagens_cota::regras::macro` verde.
- [X] T047 [US3] Teste VERMELHO em `src-tauri/src/listagens_cota/agregacao.rs`: `classificar_vinculados(conn, &resultados_cruzamento) -> Vec<Classificado>` (`Classificado { person_id, tipo, classe, macro: Option<Macrocategoria>, forma: FormaCanonica, sexo, divergente }`; `macro` só quando `Cotista`) e `agregados_brutos(&classificados, &cobertura, filtro) -> AgregadosBrutos` com T1 (classe × sexo F/M/N com totais de linha, coluna e geral), T2 (macrocategoria × sexo; total de coluna e geral = linha "Cotista" de T1), T3 (forma canônica × total, linhas = formas presentes em "todas", 0 nos demais recortes), D (divergência) para os 3 recortes; `Remunerada ∪ Voluntaria = Todas` por célula; sexo fora de M/F e cota em branco → "não informado" (FR-029). Cenário sintético com contagens esperadas escritas à mão. Aceite: `cargo test listagens_cota::agregacao::brutos` falha (FR-018, US3-1/3/4/6).
- [X] T048 [US3] Implementar `Classificado`, `classificar_vinculados`, `agregados_brutos`, `AgregadosBrutos` (pub, usado pelo teste SC-010) em `src-tauri/src/listagens_cota/agregacao.rs`. Aceite: `cargo test listagens_cota::agregacao::brutos` verde.
- [X] T049 [US3] Teste VERMELHO em `src-tauri/src/listagens_cota/agregacao.rs`: `montar_view(conn, filtro, limiar, hoje) -> Result<CotaSexoView, AppError>` produz as estruturas de `data-model.md §3.3` (`TabelaAgregada`, `LinhaAgregada`, `Celula{valor, exibicao, estado}`, `legenda`, `cobertura`, `divergencia`); `estado = "sem_listagens"` com `lc_*` vazias, `"sem_bolsistas"` sem orientações com bolsa, `"ok"` caso contrário (FR-028, US3-8); serialização JSON em snake_case com o recorte pedido; filtro inválido → `AppError::Validation`; **nenhum campo da resposta serializada contém matrícula, nascimento, rótulo bruto de cota ou nome** (varrer o JSON em busca de sentinelas semeadas em `lc_*`) (FR-018). Nesta fase todas as células saem `publicada`; a supressão é conectada na T063. Aceite: `cargo test listagens_cota::agregacao::view` falha.
- [X] T050 [US3] Implementar `montar_view`, `CotaSexoView` e tipos de tabela em `src-tauri/src/listagens_cota/agregacao.rs` (rótulos de exibição, legenda e formatação de números vêm do núcleo). Aceite: `cargo test listagens_cota::agregacao::view` verde.
- [X] T051 [US3] Teste VERMELHO em `src-tauri/src/commands.rs`: `listagens_cota_get_view(filtro, limiar)` com gate na 1ª linha (sem sessão → `org_unauthorized`/`unauthenticated`); filtro padrão `todas`; `limiar` efetivo = `limiar_efetivo(...)`; filtro desconhecido → `validation`; `hoje` = data local passada ao domínio. Aceite: `cargo test commands::listagens_get_view` falha (contracts/ipc-commands §3).
- [X] T052 [US3] Implementar `listagens_cota_get_view` em `src-tauri/src/commands.rs` e registrá-lo em `generate_handler!` de `src-tauri/src/lib.rs`. Aceite: `cargo test commands::listagens_get_view` verde.
- [X] T053 [US3] Teste de integração em `src-tauri/tests/listagens_cota.rs` (VERMELHO até T050/T052 conectarem tudo): cenário ponta a ponta sintético (importar planilhas → popular `hv2_advisorships` → `montar_view`) conferindo T1/T2/T3, cobertura (soma = total para os 3 filtros, SC-005), divergência (US3-2) e que trocar o filtro altera os totais como esperado. Aceite: `cargo test --test listagens_cota visao` verde.

**Checkpoint**: resposta analítica completa no núcleo, ainda sem supressão.

---

## Phase 6: User Story 4 - Proteger dados sensíveis e suprimir células pequenas (Priority: P1)

**Goal**: supressão primária + complementar auditada e conjunta nos 3 recortes, gate em todos os comandos, limpeza segura (FR-021, FR-022, FR-025, SC-006, SC-007).

**Independent Test**: sem sessão todos os comandos são negados; com sessão, nenhuma célula abaixo do limiar mostra valor nem é dedutível; "Limpar" apaga tudo.

- [X] T054 [US4] Teste VERMELHO em `src-tauri/src/listagens_cota/supressao.rs`: modelo e primária — `CelulaId { recorte, tabela (T1|T2|T3|D), linha, coluna }` com ordem canônica recorte → tabela → linha → coluna, `EstadoCelula { Publicada, Primaria, Complementar, Fixa }`, `Equacao { total, partes }` (linhas, colunas, T2→T1, T3→T1 e `todas = remunerada + voluntária`); `suprimir_primarias(valores, limiar)`: `1 ≤ v < L` → `Primaria`, zeros ficam `Publicada` (e nunca servem de complemento), total geral de T1 de cada recorte é `Fixa`; `L ≥ 5` imposto (limiar < 5 vira 5). Aceite: `cargo test listagens_cota::supressao::primaria` falha (R10, R17).
- [X] T055 [US4] Implementar os tipos e `suprimir_primarias` em `src-tauri/src/listagens_cota/supressao.rs`. Aceite: `cargo test listagens_cota::supressao::primaria` verde.
- [X] T056 [US4] Teste VERMELHO em `src-tauri/src/listagens_cota/supressao.rs`: `suprimir_complementares` — enquanto houver equação com exatamente uma célula suprimida, suprime a célula publicada, não fixa e não nula de MENOR valor na equação (empate: ordem canônica); casos dirigidos: uma primária por linha (US4-2); diferenciação entre recortes (primária em "remunerada" não pode ser obtida por `todas − voluntária`); sem candidato na equação → `insuficiente` para a `(recorte, tabela)` (todas as células internas retidas em todos os recortes). Aceite: `cargo test listagens_cota::supressao::complementar` falha (R10).
- [X] T057 [US4] Implementar `suprimir_complementares` em `src-tauri/src/listagens_cota/supressao.rs`. Aceite: `cargo test listagens_cota::supressao::complementar` verde.
- [X] T058 [US4] Teste VERMELHO em `src-tauri/src/listagens_cota/supressao.rs`: `auditar(&estado, &valores, &equacoes, limiar) -> Vec<CelulaId>` retorna células ainda expostas — (1) posto: eliminação gaussiana exata com frações `i128` sobre o sistema com valores publicados substituídos; célula suprimida que é combinação linear das equações é exposta (caso "ponte entre ciclos"); (2) limites: propagação de intervalos até ponto fixo (primária ∈ [1, L−1], complementar ∈ [L, total geral], publicada = valor); `min = max` expõe (ex.: duas primárias somando 2). Aceite: `cargo test listagens_cota::supressao::auditoria` falha.
- [X] T059 [US4] Implementar `auditar` e o laço `aplicar_supressao(...) -> ResultadoSupressao` (repete complementar+auditoria até ponto fixo; só devolve resultado aprovado; termina porque o conjunto suprimido só cresce; `insuficiente` por `(recorte, tabela)`) em `src-tauri/src/listagens_cota/supressao.rs`. Aceite: `cargo test listagens_cota::supressao::auditoria` verde.
- [X] T060 [US4] Teste VERMELHO em `src-tauri/src/listagens_cota/supressao.rs`: força bruta — tabelas pequenas geradas por semente fixa (PRNG simples sem crate novo) com T1/T2/T3 e 3 recortes; enumera todas as soluções inteiras não negativas compatíveis com o publicado e afirma que toda célula `Primaria`/`Complementar` admite ≥ 2 valores (SC-006); casos "tudo pequeno ⇒ insuficiente". Aceite: `cargo test listagens_cota::supressao::forca_bruta` falha ou, se já verde pela T059, passar a ser regressão bloqueante (se verde de imediato, registrar e corrigir só se algum caso expuser célula).
- [X] T061 [US4] Ajustar `aplicar_supressao` em `src-tauri/src/listagens_cota/supressao.rs` até `cargo test listagens_cota::supressao` ficar 100% verde (incluindo força bruta).
- [X] T062 [US4] Teste VERMELHO em `src-tauri/src/listagens_cota/agregacao.rs`: `montar_view` aplica a supressão conjuntamente aos 3 recortes e devolve só o recorte pedido; células `primaria`/`complementar` têm `valor: None` e `exibicao` `"< 5"`/`"x"` (legenda em `legenda`); zeros publicados como `0`; cobertura nunca suprimida (R17); `estado = "dados_insuficientes"` e nenhum número quando todas as células internas de T1 do recorte ficam suprimidas (edge case); trocar o filtro nunca permite deduzir célula suprimida do outro (comparar as 3 views); limiar passado 3 vira 5, 8 permanece 8. Aceite: `cargo test listagens_cota::agregacao::supressao_na_view` falha (FR-021, SC-006).
- [X] T063 [US4] Integrar `supressao::aplicar_supressao` em `montar_view` em `src-tauri/src/listagens_cota/agregacao.rs` e substituir os estados `publicada` provisórios (T050). Aceite: `cargo test listagens_cota::agregacao` e `cargo test --test listagens_cota visao` verdes.
- [X] T064 [US4] Teste VERMELHO em `src-tauri/src/listagens_cota/mod.rs` (SQLite temporário): `limpar(conn) -> ListagensClearSummary { arquivos_removidos, matriculas_removidas, pessoas_removidas }` apaga as 4 tabelas numa transação com `PRAGMA secure_delete = ON` e roda `VACUUM`; segunda chamada devolve zeros (idempotente); após limpar, o arquivo `hub.db` em disco NÃO contém bytes-sentinela semeados em `lc_pessoas.nome_normalizado` e `lc_matriculas.cota` (FR-025, R14). Aceite: `cargo test listagens_cota::tests::limpar` falha.
- [X] T065 [US4] Implementar `limpar` em `src-tauri/src/listagens_cota/mod.rs`. Aceite: `cargo test listagens_cota::tests::limpar` verde.
- [X] T066 [US4] Teste VERMELHO em `src-tauri/src/commands.rs`: gate para os 5 comandos — um teste de integração por comando que, sem sessão `egressos-dados`, retorna `org_unauthorized` (e `unauthenticated` sem login local) para `listagens_cota_status`, `listagens_cota_import`, `listagens_cota_get_view`, `listagens_cota_list_review`, `listagens_cota_clear`; estender o teste `session_is_checked_before_any_file_dialog_or_user_file_read` (ou criar teste irmão por inspeção de fonte) para exigir `require_egressos_dados_session` na primeira linha de cada um. Para `clear` e `list_review` o teste fica vermelho até T067 e T071 (comandos ainda inexistentes). Aceite: `cargo test commands::listagens_gate` falha (SC-007, FR-022).
- [X] T067 [US4] Implementar `#[tauri::command(async)] listagens_cota_clear` em `src-tauri/src/commands.rs` (gate na 1ª linha, conexão, `listagens_cota::limpar`) e registrá-lo em `generate_handler!` em `src-tauri/src/lib.rs`. Aceite: `cargo test commands::listagens_gate` verde para `clear` (o caso de `list_review` fecha na T071).

**Checkpoint**: o núcleo atende US1–US4; supressão provada; gate e limpeza prontos.

---

## Phase 7: User Story 5 - Revisar nomes sem correspondência e ambíguos (Priority: P2)

**Goal**: lista nominal restrita à área autenticada, sem matrícula/nascimento/cota (FR-023).

**Independent Test**: com homônimos e ausentes, cada grupo aparece com seus candidatos e nenhum entra nas contagens.

- [X] T068 [US5] Teste VERMELHO em `src-tauri/src/listagens_cota/agregacao.rs` (ou novo `revisao` interno ao módulo): `listar_revisao(conn, filtro, situacao: Option<&str>, hoje) -> Vec<RevisaoItem>` (`data-model.md §3.4`): ambíguos trazem `candidatos` (nº de pessoas) e `cursos_candidatos` distintos sem matrícula (US5-1); sem correspondência/bolsa anterior trazem nome do bolsista (do Horizon), situação e `bolsas {programa, patrocinador, inicio, fim, remunerada, status}` (US5-2); `possivel_variacao_nome = true` quando 1º e último token coincidem com uma pessoa da listagem, sem vínculo automático (US5-3); ordenação por situação, nome normalizado do bolsista, `person_id`; `situacao` inválida → `Validation`; serialização sem matrícula, nascimento, cota nem nome de pessoa da listagem. Aceite: `cargo test listagens_cota::revisao` falha.
- [X] T069 [US5] Implementar `listar_revisao` e `RevisaoItem` e expô-los em `src-tauri/src/listagens_cota/mod.rs`. Aceite: `cargo test listagens_cota::revisao` verde.
- [X] T070 [US5] Teste VERMELHO em `src-tauri/src/commands.rs`: `listagens_cota_list_review(filtro, situacao)` com gate na 1ª linha e repasse dos argumentos opcionais. Aceite: `cargo test commands::listagens_review` falha (contracts/ipc-commands §4).
- [X] T071 [US5] Implementar `listagens_cota_list_review` em `src-tauri/src/commands.rs` e registrá-lo em `src-tauri/src/lib.rs`. Aceite: `cargo test commands::listagens_review` e `cargo test commands::listagens_gate` verdes.
- [X] T072 [US5] Teste de integração em `src-tauri/tests/listagens_cota.rs`: cenário sintético com ambíguos, ausentes e bolsa anterior; a união de `listar_revisao(todas)` + vinculados = total de bolsistas e nenhum item da revisão aparece nas contagens de T1. Aceite: `cargo test --test listagens_cota revisao` verde.

**Checkpoint**: todas as histórias funcionais no núcleo.

---

## Phase 8: Exclusões e sentinelas (FR-024, SC-008, R14)

**Purpose**: provar que nenhuma tabela `lc_*` vaza para IA, ZIP/GitHub, gráficos personalizados ou snapshots. Todos os testes semeiam valores-sentinela (ex.: `SENTINELA_LC_NOME`, `SENTINELA_LC_COTA`) em `lc_*` com a ajuda de `fixtures`/INSERT direto.

- [X] T073 [P] Teste em `src-tauri/src/ai_chatbot.rs` (módulo de testes): com `lc_*` populadas por sentinelas, o contexto serializado de `build_workspace_context` para TODOS os `VALID_SCOPES` não contém sentinelas nem a substring `lc_`; nenhum escopo novo foi adicionado a `VALID_SCOPES`. Aceite: `cargo test ai_chatbot::lc_exclusao` (regressão; deve passar — se falhar, corrigir a listagem de tabelas do contexto) (042, R14).
- [X] T074 [P] Teste em `src-tauri/src/export.rs` (módulo de testes): ZIPs de `build_archive` e `build_horizon_v2_archive` gerados com e sem `lc_*` populadas são byte a byte idênticos e sem sentinelas (Princípio II, SC-008); e o conjunto usado por `github_upload` (mesmos builders) herda a garantia. Aceite: `cargo test export::lc_exclusao`.
- [X] T075 [P] Teste em `src-tauri/src/egressos_dados_domain.rs` (módulo de testes): `export_files_in_memory` com `lc_*` populadas não contém sentinelas nem arquivos `lc_*` (cobre `egressos_dados_sync_upload`). Aceite: `cargo test egressos_dados_domain::lc_exclusao`.
- [X] T076 [P] Teste em `src-tauri/src/analytics.rs` (módulo de testes): `create_custom_chart` com escopo `listagens-cota` / entidade `lc_matriculas` falha ou não gera seção; nenhum escopo novo existe. Aceite: `cargo test analytics::lc_exclusao`.
- [X] T077 Teste VERMELHO em `src-tauri/src/import.rs` (módulo de testes): `snapshot_with_prefix(conn, data_dir, "hub")` com `lc_*` populadas gera um `.db` em que as 4 tabelas estão vazias e o arquivo inteiro não contém os bytes-sentinela (cobre os 5 chamadores de snapshot: Horizon, Horizon v2, SRC, Egressos, Egressos-Dados); o banco de origem permanece intacto. Aceite: `cargo test import::snapshot_lc` falha (R14).
- [X] T078 Implementar em `src-tauri/src/import.rs::snapshot_with_prefix`: após o backup, abrir a cópia, `PRAGMA secure_delete = ON`, `DELETE` em cada tabela de `registry::listagens_cota_tables()` e `VACUUM`. Aceite: `cargo test import::` verde.
- [X] T079 Teste de integração em `src-tauri/tests/listagens_cota.rs`: `.gitignore` contém `dados-locais/` e `listagem_*.xlsx` (lido de `CARGO_MANIFEST_DIR/../.gitignore`) e nenhuma importação cria arquivo `.xlsx` dentro do repositório. Aceite: `cargo test --test listagens_cota gitignore` verde (SC-008).

**Checkpoint**: nenhum canal de saída transporta dados `lc_*`.

---

## Phase 9: Front-end (US1, US3, US4, US5)

**Purpose**: página `/egressos-dados/listagens` só com apresentação; toda regra permanece em Rust (Princípio VI). Acoplamento apenas por `frontend/src/services/api.js`.

- [X] T080 [US1] Teste VERMELHO em `frontend/tests/unit/api.test.js`: cada rota de `contracts/frontend-routes.md §1` chama o comando certo com os argumentos certos, inclusive nulos — `GET /listagens-cota/status` → `listagens_cota_status`; `POST /listagens-cota/import` → `{ paths: b?.paths ?? null, selecao: b?.selecao ?? null }`; `GET /listagens-cota/view?filtro=…&limiar=…` → `{ filtro: q.get('filtro') ?? null, limiar: q.has('limiar') ? Number(q.get('limiar')) : null }`; `GET /listagens-cota/review?filtro=…&situacao=…`; `DELETE /listagens-cota/data` → `listagens_cota_clear`; e `onListagensCotaImportProgress(cb)` escuta `listagens-cota-import://progress`. Aceite: `cd frontend && npm test -- api.test` falha.
- [X] T081 [US1] Implementar as 5 rotas e `export function onListagensCotaImportProgress` em `frontend/src/services/api.js` (mesmo padrão de `onEgressosDadosImportProgress`). Aceite: `npm test -- api.test` verde.
- [X] T082 [US4] Teste VERMELHO em `frontend/tests/unit/EgressosDadosWorkspace.test.jsx`: `mode="listagens"` NÃO renderiza `ListagensCotaPage` sem autorização (mostra o formulário de token) e renderiza com `authorized: true`; `kind: "org_unauthorized"` devolve ao gate. Aceite: `npm test -- EgressosDadosWorkspace` falha.
- [X] T083 [US4] Implementar `mode="listagens"` em `frontend/src/components/EgressosDadosWorkspace.jsx` (importando `ListagensCotaPage`; criar antes um stub mínimo `export default function ListagensCotaPage(){ return null; }` em `frontend/src/components/ListagensCotaPage.jsx`, que a T085 completa), criar `frontend/src/pages/egressos-dados/listagens.astro` (`<EgressosDadosDashboard>` + `<EgressosDadosWorkspace mode="listagens" client:load />`), adicionar o item de menu "Bolsistas × Cota" em `frontend/src/layouts/EgressosDadosDashboard.astro` (sem painel de Assistente IA nesta página) e a rota `/egressos-dados/listagens` em `ROUTES` de `src-tauri/src/lib.rs`, atualizando o teste de contagem de rotas (46 → 47, comentário "SEP-043"). Aceite: `npm test -- EgressosDadosWorkspace` e `cd src-tauri && cargo test lib::` verdes.
- [X] T084 [US1] Teste VERMELHO em `frontend/tests/unit/ListagensCotaPage.test.jsx` (mock de `api.js`): estado vazio `sem_listagens` orienta importar; botões "Escolher pasta"/"Escolher arquivos" chamam `POST /listagens-cota/import` com `selecao`; atalho para `pasta_sugerida` só quando `pasta_sugerida_existe`; barra de progresso reage a `onListagensCotaImportProgress`; resumo exibe arquivos lidos/rejeitados/ignorados/com aviso, linhas por motivo, matrículas, pessoas, períodos e formas não catalogadas; erro `org_unauthorized` volta ao gate. Aceite: `npm test -- ListagensCotaPage` falha.
- [X] T085 [US1] Completar `frontend/src/components/ListagensCotaPage.jsx` (substituindo o stub da T083) com a seção de importação (status, botões, progresso, resumo) e estados vazios conforme `estado`. Aceite: testes de T084 verdes.
- [X] T086 [US3] Teste VERMELHO em `frontend/tests/unit/ListagensCotaPage.test.jsx`: a partir de um `CotaSexoView` de exemplo renderiza T1, T2 (detalhe dos cotistas) e T3 (forma de ingresso) com o mesmo renderizador de tabela; célula suprimida mostra `Celula.exibicao` ("< 5"/"x") e NÃO desenha barra; barras empilhadas F/M/não informado só de `Celula.valor` publicado; indicador de divergência; legenda vinda do núcleo; cartões de cobertura exibem os valores recebidos (soma = total) e o aviso de `orientacoes_sem_person_id`; `sem_bolsistas` orienta importar o pacote Horizon v2; `dados_insuficientes` mostra mensagem sem números; trocar o filtro "Tipo de bolsa" refaz `GET /listagens-cota/view?filtro=`. Aceite: `npm test -- ListagensCotaPage` falha nos novos casos.
- [X] T087 [US3] Implementar a visão (filtro, cobertura, T1 com barras Tailwind, T2, T3, divergência, legenda) em `frontend/src/components/ListagensCotaPage.jsx`, sem nenhuma regra de cota/normalização/cruzamento/supressão no JS. Aceite: testes de T086 verdes.
- [X] T088 [US5] Teste VERMELHO em `frontend/tests/unit/ListagensCotaPage.test.jsx`: seção recolhível "Revisão" chama `GET /listagens-cota/review` com filtro de situação e exibe nome do bolsista, situação, bolsas, nº/cursos de candidatos e selo "possível variação de nome", sem nenhum campo/coluna de matrícula, nascimento ou cota; "Limpar dados importados" exige confirmação explícita antes de `DELETE /listagens-cota/data` e recarrega o status. Aceite: `npm test -- ListagensCotaPage` falha nos novos casos.
- [X] T089 [US5] Implementar a revisão e a limpeza com confirmação em `frontend/src/components/ListagensCotaPage.jsx`. Aceite: `cd frontend && npm test` verde por completo.

**Checkpoint**: fluxo completo no app (importar → visão → revisão → limpar).

---

## Phase 10: Verificação opt-in com dados reais (SC-010, R13)

- [X] T090 Criar `src-tauri/tests/listagens_cota_dados_reais.rs` com um teste `#[ignore]` (`verifica_sc010_com_dados_reais`): lê `RH_LISTAGENS_DIR` (padrão `../dados-locais/listagens` relativo a `CARGO_MANIFEST_DIR`) e UMA fonte de bolsistas — `RH_ADVISORSHIPS_JSON` (padrão `../exports/advisorships_canonical.json`, via `bolsistas_de_json`) ou `RH_HORIZON_V2_PACKAGE` (ZIP importado com `import::import_horizon_v2_archive` em banco temporário, via `bolsistas_do_banco`); ambas definidas → falha pedindo uma só; sem os dados → FALHA com mensagem orientando as variáveis (opt-in não passa em silêncio). Compara só agregados ANTES da supressão (`agregados_brutos`): com `advisorships_canonical.json`, asserções exatas da SC-010 (365 bolsistas; 267 vinculados, 0 ambíguos, 90 bolsa anterior, 8 sem correspondência; cotistas 100 (48 F, 52 M), não cotistas 156 (40 F, 116 M), não informados 11 (3 F, 8 M); PPI 58, EP + renda 19, EP 17, PcD 6, Outras 0); com outra fonte só invariantes (soma da cobertura = total; cotistas = soma das macrocategorias; 0 ambíguos vinculados). Mensagens de falha mostram só contagens, nunca valores pessoais. Aceite: `cd src-tauri && cargo test` (sem `--ignored`) não o executa e fica verde; execução local opcional: `RH_LISTAGENS_DIR=../dados-locais/listagens RH_ADVISORSHIPS_JSON=../exports/advisorships_canonical.json cargo test --test listagens_cota_dados_reais -- --ignored --nocapture`.

---

## Phase 11: Polish & Cross-Cutting

- [X] T091 [P] Atualizar `README.md` (seção "Projeto Egressos — Dados": nova página "Bolsistas × Cota", requisito de sessão `egressos-dados`, indisponível offline, dados nunca saem da máquina, pasta `dados-locais/listagens/`) e `docs/index.md` / `docs/index.en.md` / `docs/patch-notes.md` / `docs/patch-notes.en.md` com entrada da spec 043 (sem dados reais).
- [X] T092 [P] Percorrer `specs/043-listagens-cota/quickstart.md` §1 e §3: rodar `cd src-tauri && cargo test`, `cd frontend && npm test`, `cd frontend && npm run build` (confirmar que `/egressos-dados/listagens` é gerada) e a validação manual com `make run` usando apenas planilhas sintéticas ou, localmente, as reais; conferir `git status --ignored dados-locais`. Registrar divergências no próprio quickstart se houver.
- [X] T093 Revisão de privacidade: `grep -rn` em `src-tauri/src/listagens_cota/`, `src-tauri/tests/` e `frontend/` por nomes, matrículas ou datas reais, `println!`/`console.log` com valores pessoais, e por qualquer campo de nascimento em `lc_*`; confirmar que mensagens de erro e `avisos_json` só têm contagens/números de linha. Aceite: nenhum achado.
- [X] T094 `cd src-tauri && cargo fmt --check` (corrigir com `cargo fmt`) e `cargo clippy --all-targets -- -D warnings` sem avisos novos.
- [X] T095 Suíte completa final: `cd src-tauri && cargo test` e `cd frontend && npm test`; ambas verdes, com o teste de T090 apenas `ignored`.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sem dependências. T001 antes de qualquer tarefa que compile `calamine`; T002→T003; T004→T005; T006 depende de T001.
- **Foundational (Phase 2)**: depende da Phase 1; T007→T008; T009→T010; T011→T012 (precisa de T001); T013→T014 (precisa de T008, T010, T012). Bloqueia todas as histórias.
- **US1 (Phase 3)**: depende da Phase 2. Cadeia sequencial em `importacao.rs` (T015→…→T026), depois T027–T028 (`mod.rs`), T029–T030 (`commands.rs`).
- **US2 (Phase 4)**: depende da US1 para `lc_*` populadas nos testes (T026) e da Phase 2; `bolsistas.rs` (T031–T034) não depende da US1 e pode começar em paralelo à US1 com outro implementador (arquivo distinto).
- **US3 (Phase 5)**: depende da US2 (`cruzar`, `Cobertura`); `regras.rs` (T041–T046) é independente de US1/US2 e pode ser feita em paralelo a elas.
- **US4 (Phase 6)**: `supressao.rs` (T054–T061) é independente (função pura) e pode ser feita em paralelo a qualquer fase após a Phase 1; a integração (T062–T063) exige US3; limpeza (T064–T065) exige US1; gate (T066–T067) exige T030/T052.
- **US5 (Phase 7)**: depende de US2 (cruzamento) e do esqueleto de commands.
- **Exclusões (Phase 8)**: T073–T076 dependem de T003/T005 (schema + registry) e podem rodar a qualquer momento depois; T077→T078 depende de T005; T079 depende de T026.
- **Front-end (Phase 9)**: depende dos contratos (Phases 3–7 concluídas no núcleo para integração real, mas os testes usam mock de `api.js`, então T080–T081 podem começar após a Phase 1). T083 depende de T082 e cria o stub do componente que T085 completa.
- **Dados reais (Phase 10)**: depende de T034, T048, T063.
- **Polish (Phase 11)**: depende de tudo.

### Parallel Opportunities

- Setup: T002 ∥ T004 (arquivos distintos: `db.rs` e `registry.rs`).
- Foundational: T007–T008 (normalizacao), T009–T010 (`mod.rs`) e T011–T012 (`fixtures.rs`) tocam arquivos distintos e podem andar em paralelo, mas dentro de cada par teste→implementação é sequencial.
- Fases de núcleo independentes por arquivo: `bolsistas.rs` (T031–T034), `regras.rs` (T041–T046) e `supressao.rs` (T054–T061) não dependem entre si.
- Exclusões: T073 ∥ T074 ∥ T075 ∥ T076 (quatro arquivos distintos).
- Polish: T091 ∥ T092.
- Front-end: T080–T081 (`api.js`) ∥ T082–T083 (`EgressosDadosWorkspace`) ∥ início de T084–T085 (`ListagensCotaPage`); as tarefas T084–T089 tocam o mesmo arquivo e são sequenciais.

### Exemplo de execução em paralelo (equipe de 3)

```text
Dev A: T007→T008, T015→T026 (normalizacao, importacao)
Dev B: T031→T034 (bolsistas), T041→T046 (regras)
Dev C: T054→T061 (supressao), T073–T076 (exclusões)
Depois: integração T035–T040, T047–T053, T062–T072 em sequência.
```

---

## Implementation Strategy

### MVP Scope

As quatro histórias P1 (US1–US4) são inseparáveis para liberar a funcionalidade: a visão (US3) sem supressão e sem gate (US4) não pode ser exposta (LGPD). **MVP = T001–T067 (núcleo Rust completo das US1–US4) + T073–T079 (exclusões) + T080–T089 (front-end)**. Marcos demonstráveis:

1. **T001–T030**: US1 sozinha já é demonstrável e testável via `cargo test` (importar, reimportar, resumo, status, gate).
2. **T031–T053**: cruzamento e visão no núcleo (apenas teste; não expor a usuários sem a US4).
3. **T054–T067**: supressão, limpeza e gate de todos os comandos → núcleo liberável.
4. **T073–T079**: provas de exclusão (SC-008) → obrigatório antes de qualquer release.
5. **T080–T089**: interface; **T068–T072 (US5, P2)** pode ser entregue num incremento posterior sem afetar a resposta principal (a seção de revisão do front-end T088–T089 acompanha a US5).
6. **T090** (opt-in local) e **T091–T095** (Polish) fecham a feature.

### Incremental Delivery

Red → Green por unidade; um commit lógico por par teste/implementação; `cargo test` e `npm test` verdes ao fim de cada fase. Não commitar planilhas, nomes ou matrículas reais.

### Resumo de contagem

| Fase / história | Tarefas (por rótulo) | Quantidade |
|-----------------|----------------------|-----------|
| 1 Setup | T001–T006 | 6 |
| 2 Foundational | T007–T014 | 8 |
| US1 (núcleo T015–T030 + front T080–T081, T084–T085) | rótulo `[US1]` | 20 |
| US2 (T031–T040) | rótulo `[US2]` | 10 |
| US3 (núcleo T041–T053 + front T086–T087) | rótulo `[US3]` | 15 |
| US4 (núcleo T054–T067 + front T082–T083) | rótulo `[US4]` | 16 |
| US5 (núcleo T068–T072 + front T088–T089) | rótulo `[US5]` | 7 |
| 8 Exclusões/sentinelas | T073–T079 | 7 |
| 10 Dados reais (opt-in) | T090 | 1 |
| 11 Polish | T091–T095 | 5 |
| **Total** | | **95** |

(A Phase 9 reúne T080–T089 do front-end, já contados nas histórias acima.)
