# Feature Specification: Exportação do Horizon em Parquet (`exports_parquet.zip` — Spec 038)

**Feature Branch**: `049-horizon-parquet-export`  
**Created**: 2026-12-09  
**Status**: Draft  
**Input**: Exportar o Horizon também em Parquet (`exports_parquet.zip` no formato spec 038 do `horizon_etl`) [Issue #9]: Ao exportar a aba Horizon (e no envio de pacote direto ao GitHub), gerar também o `exports_parquet.zip` a partir do `exports_canonical.zip` recém-gerado, enviando ambos no mesmo commit no mesmo diretório (ex.: `data/exports/exports_canonical.zip` e `data/exports/exports_parquet.zip`). Seguir exatamente o layout da spec 038 do `horizon_etl` (apenas arquivos da raiz do ZIP JSON, mantendo `research_group_relationship_graphs/` e `project_sigpesq_files_json/` só no JSON): listas de objetos viram `<nome>.parquet` + `<nome>.cols.json`; grafos (objeto com `graph.nodes` e `graph.edges`) viram `<nome>.nodes.parquet`, `<nome>.nodes.cols.json`, `<nome>.edges.parquet`, `<nome>.edges.cols.json` e `<nome>.meta.json`; tabelas embrulhadas (`horizon_ids_canonical` chave `ids`, `horizon_id_aliases_canonical` chave `aliases`, `source_document_states_canonical` chave `documents`) viram `<nome>.parquet` + `<nome>.cols.json` + `<nome>.meta.json`; demais arquivos (marts, manifestos, resumos, `curation_report.json`, `export_manifest.json`) permanecem como `<nome>.json` com bytes idênticos. Aplicar tipagem estrita das colunas (aninhado/misto -> texto JSON com `ensure_ascii=False` em `json_columns`; só inteiros -> int64 nullable; números com fração -> float64; só texto -> string; só booleano -> bool; vazio -> coluna vazia), compressão `zstd`, limite máximo de 100 MB por arquivo e para o pacote, determinismo byte a byte e falha atômica (nunca gerar/enviar pacote Parquet parcial).

## Clarifications

### Session 2026-12-09

- Q: Como o envio duplo (`exports_canonical.zip` + `exports_parquet.zip` no mesmo commit) deve conviver com o envio de curadoria (`data/curation/horizon_curations.json`) entregue na Issue #7? → A: Exportação local gera `exports_canonical.zip` + `exports_parquet.zip` no Horizon v2 e no Horizon legado; envio ao GitHub de pacote ZIP (`horizon`) envia ambos no mesmo commit; `horizon_v2` mantém envio de `data/curation/horizon_curations.json` intacto.
- Q: Na exportação local, caso o curador salve o pacote JSON com um nome diferente de `exports_canonical.zip`, qual deve ser o nome do pacote Parquet gravado no mesmo diretório? → A: Sempre gravar como `exports_parquet.zip` no mesmo diretório do ZIP JSON escolhido.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Gerar `exports_parquet.zip` compatível com a Spec 038 a partir do `exports_canonical.zip` (Priority: P1)

Sempre que o curador exportar a base do Horizon (em arquivo local ou para publicação direta), o aplicativo gera o pacote `exports_parquet.zip` diretamente a partir do `exports_canonical.zip` recém-criado, seguindo exatamente o layout da spec 038 do `horizon_etl` para que o `horizon_dashboard` possa consumir os dados imediatamente sem ajustes manuais.

**Why this priority**: É o núcleo da Issue #9: sem `exports_parquet.zip` no formato exato da spec 038, o `horizon_dashboard` recusa o pacote com erro durante o build.

**Independent Test**: Gerar `exports_parquet.zip` a partir de um `exports_canonical.zip` contendo tabelas (incluindo tabela vazia e colunas mistas/aninhadas/int64/float64/string/bool/nulas), um grafo (`graph.nodes` + `graph.edges`), tabelas embrulhadas (`horizon_ids_canonical.json`, `horizon_id_aliases_canonical.json`, `source_document_states_canonical.json`), arquivos pass-through (`export_manifest.json`, marts, `curation_report.json`) e subdiretórios (`research_group_relationship_graphs/`, `project_sigpesq_files_json/`). Verificar que: (1) somente arquivos da raiz entram no ZIP Parquet; (2) cada tipo gera exatamente o conjunto esperado de `.parquet`, `.cols.json`, `.meta.json` ou `.json`; (3) toda tabela lida de volta reproduz fielmente o JSON original; (4) duas execuções sobre o mesmo ZIP JSON geram pacotes Parquet idênticos byte a byte.

**Acceptance Scenarios**:

1. **Given** um `exports_canonical.zip` contendo uma tabela JSON (lista de objetos, inclusive lista vazia) na raiz, **When** o `exports_parquet.zip` é gerado, **Then** o pacote contém `<nome>.parquet` (comprimido em `zstd`) e `<nome>.cols.json` com `{"json_columns": [...]}` na ordem das colunas.
2. **Given** um `exports_canonical.zip` contendo um grafo JSON na raiz (objeto com `graph.nodes` e `graph.edges`), **When** o `exports_parquet.zip` é gerado, **Then** o pacote contém `<nome>.nodes.parquet`, `<nome>.nodes.cols.json`, `<nome>.edges.parquet`, `<nome>.edges.cols.json` e `<nome>.meta.json` com `metadata`, `graph_stats` e `graph` (`directed`, `multigraph`, `graph`).
3. **Given** um `exports_canonical.zip` contendo tabelas embrulhadas na raiz (`horizon_ids_canonical.json` com chave `ids`, `horizon_id_aliases_canonical.json` com chave `aliases`, `source_document_states_canonical.json` com chave `documents`), **When** o `exports_parquet.zip` é gerado, **Then** cada uma gera `<nome>.parquet`, `<nome>.cols.json` e `<nome>.meta.json` (todas as chaves do objeto exceto a chave das linhas).
4. **Given** um `exports_canonical.zip` contendo marts, manifestos (`export_manifest.json`), resumos, `curation_report.json` na raiz e subdiretórios (`research_group_relationship_graphs/`, `project_sigpesq_files_json/`), **When** o `exports_parquet.zip` é gerado, **Then** os arquivos não tabulares da raiz são copiados com bytes idênticos e nenhum arquivo de subdiretório entra no `exports_parquet.zip`.
5. **Given** o mesmo `exports_canonical.zip` é convertido duas vezes seguidas, **When** os dois `exports_parquet.zip` são comparados, **Then** os arquivos são idênticos byte a byte (determinismo total).

---

### User Story 2 - Exportação local dupla (`exports_canonical.zip` + `exports_parquet.zip`) (Priority: P1)

Ao exportar a base do Horizon para o computador local, o curador salva o `exports_canonical.zip` escolhido e o aplicativo gera automaticamente o `exports_parquet.zip` irmão no mesmo diretório, derivado exatamente daquela exportação, informando ambos os caminhos no resumo de sucesso.

**Why this priority**: Garante que a exportação local produza os dois artefatos sincronizados prontos para validação local no `horizon_dashboard` (`scripts/sync-etl-data.sh`).

**Independent Test**: Acionar a exportação local da base do Horizon apontando para um diretório temporário e verificar que `exports_canonical.zip` e `exports_parquet.zip` são gravados lado a lado, que o resumo informa o caminho do pacote Parquet e que nenhuma gravação parcial ocorre caso a geração do Parquet falhe.

**Acceptance Scenarios**:

1. **Given** uma base local do Horizon com dados carregados, **When** o curador exporta o arquivo para `<dir>/exports_canonical.zip`, **Then** o sistema grava `<dir>/exports_canonical.zip` e `<dir>/exports_parquet.zip` no mesmo diretório e exibe ambos no resumo da exportação.
2. **Given** ocorre erro durante a conversão para Parquet (ex.: JSON corrompido ou limite de 100 MB excedido), **When** o curador tenta exportar, **Then** a operação falha atomicamente com mensagem clara e nenhum `exports_parquet.zip` incompleto é gravado no disco.

---

### User Story 3 - Envio atômico de ambos os pacotes no mesmo commit ao GitHub (Priority: P1)

Quando o aplicativo realiza o envio direto de um pacote ZIP do Horizon para o GitHub (por exemplo, para `data/exports/exports_canonical.zip`), ele gera automaticamente o `exports_parquet.zip` correspondente a partir do ZIP JSON recém-construído e publica **ambos** os arquivos no **mesmo commit** e no **mesmo diretório** (`<dir>/exports_canonical.zip` e `<dir>/exports_parquet.zip`), garantindo que os dois pacotes no repositório nunca fiquem de rodadas diferentes.

**Why this priority**: Garante consistência atômica no repositório de destino consumido pelo workflow `sync-etl-data.yml` do `horizon_dashboard`, sem quebrar o fluxo de envio de curadoria (`data/curation/horizon_curations.json`) introduzido na etapa 4/5.

**Independent Test**: Executar o envio de pacote direto do Horizon para um servidor GitHub simulado e verificar que um único commit inclui tanto `<dir>/exports_canonical.zip` quanto `<dir>/exports_parquet.zip` na mesma árvore, com falha atômica antes de qualquer escrita remota caso a geração do Parquet falhe ou exceda 100 MB.

**Acceptance Scenarios**:

1. **Given** o envio direto de pacote ZIP do Horizon está configurado para `data/exports/exports_canonical.zip`, **When** o curador envia para o GitHub (em nova branch ou branch existente), **Then** o commit gerado contém exatamente dois arquivos no mesmo diretório: `data/exports/exports_canonical.zip` e `data/exports/exports_parquet.zip`.
2. **Given** o envio direto está configurado para a raiz (`exports_canonical.zip`), **When** o curador envia para o GitHub, **Then** o commit gerado contém `exports_canonical.zip` e `exports_parquet.zip` na raiz do repositório.
3. **Given** a geração do `exports_parquet.zip` falha ou algum membro/pacote excede 100 MB, **When** o envio é acionado, **Then** nenhuma requisição de escrita é enviada ao GitHub e nenhum pacote parcial é publicado.
4. **Given** o envio da aba Horizon v2 está configurado para curadoria (`data/curation/horizon_curations.json`), **When** o curador envia curadoria, **Then** o fluxo de curadoria permanece 100% inalterado (enviando apenas `horizon_curations.json`).

---

### Edge Cases

- **Tabela vazia (`[]`)**: Gera `<nome>.parquet` válido com 0 linhas e `<nome>.cols.json` com `{"json_columns": []}`.
- **Coluna com todos os valores nulos/ausentes**: Gera coluna tipada como vazia/nula sem entrar em `json_columns`.
- **Coluna com mistura de tipos** (ex.: `int` e `string`, `bool` e `int`, ou `string` e objeto/lista): Promovida para texto JSON (`ensure_ascii=False`, preservando acentos UTF-8 sem escape `\uXXXX`), inclusive valores que já eram texto (codificados como string JSON com aspas), e listada em `json_columns`.
- **Coluna com inteiros e floats misturados**: Promovida para float de 64 bits (não entra em `json_columns`).
- **Coluna só com inteiros (com nulos)**: Inteiro de 64 bits que aceita nulo (`int64` nullable).
- **Ordem das colunas**: Preserva rigorosamente a ordem em que cada chave aparece pela primeira vez ao percorrer as linhas; chave ausente em uma linha vira valor nulo.
- **Limite de 100 MB**: Tanto cada membro interno quanto o arquivo `exports_parquet.zip` final devem ter tamanho `<= 100 MB` (`100 * 1024 * 1024` bytes); exceder o limite aborta toda a operação.
- **Subdiretórios do ZIP JSON**: `research_group_relationship_graphs/` e `project_sigpesq_files_json/` (ou qualquer entrada com `/`) nunca entram no `exports_parquet.zip`.
- **Outros projetos (SRC, Egressos, Egressos — Dados)**: Permanecem 100% intocados.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema MUST converter qualquer `exports_canonical.zip` recém-gerado em um `exports_parquet.zip` seguindo integralmente o layout da spec 038 do `horizon_etl`, processando exclusivamente arquivos da raiz do ZIP JSON (ignorando subdiretórios como `research_group_relationship_graphs/` e `project_sigpesq_files_json/`).
- **FR-002**: Para cada `<nome>.json` na raiz do ZIP JSON:
  - Se for lista de objetos (inclusive vazia `[]`): gerar `<nome>.parquet` e `<nome>.cols.json` (`{"json_columns": [...]}`).
  - Se for grafo (objeto contendo `graph` com `nodes` e `edges`): gerar `<nome>.nodes.parquet`, `<nome>.nodes.cols.json`, `<nome>.edges.parquet`, `<nome>.edges.cols.json` e `<nome>.meta.json` (`metadata`, `graph_stats` e `graph` com `directed`, `multigraph`, `graph`).
  - Se for tabela embrulhada (`horizon_ids_canonical` chave `ids`, `horizon_id_aliases_canonical` chave `aliases`, `source_document_states_canonical` chave `documents`): gerar `<nome>.parquet`, `<nome>.cols.json` e `<nome>.meta.json` (todas as chaves do objeto exceto a chave das linhas).
  - Qualquer outro arquivo na raiz (marts, `export_manifest.json`, resumos, `curation_report.json`): copiar como `<nome>.json` com bytes idênticos.
- **FR-003**: A inferência e serialização de colunas das tabelas Parquet MUST seguir exatamente a tabela de tipos da spec 038:
  - Colunas na ordem de primeira aparição das chaves nas linhas; chaves ausentes viram nulo.
  - Algum valor aninhado (lista/objeto) ou mais de um tipo escalar incompatível → coluna texto com cada valor não-nulo codificado em JSON UTF-8 sem escape ASCII desnecessário (`ensure_ascii=False`), listada em `json_columns`.
  - Apenas inteiros → inteiro 64-bit nullable (`int64`), fora de `json_columns`.
  - Apenas números com pelo menos um decimal → float 64-bit nullable (`float64`), fora de `json_columns`.
  - Apenas texto → texto UTF-8 nullable, fora de `json_columns`.
  - Apenas booleanos → booleano nullable, fora de `json_columns`.
  - Nenhum valor não-nulo → coluna vazia/nula, fora de `json_columns`.
- **FR-004**: Todos os arquivos `.parquet` gerados MUST usar compressão `zstd` compatível com leitura pelo `horizon_dashboard` (`hyparquet` + `hyparquet-compressors`).
- **FR-005**: A geração de `exports_parquet.zip` MUST ser determinística byte a byte (mesma ordem de entradas, timestamps fixos no ZIP, mesma serialização JSON/Parquet): converter o mesmo `exports_canonical.zip` duas vezes produz dois arquivos `exports_parquet.zip` idênticos.
- **FR-006**: O sistema MUST validar que cada arquivo interno do pacote Parquet e o próprio `exports_parquet.zip` não excedem 100 MB (`100 * 1024 * 1024` bytes); em qualquer erro de conversão ou limite excedido, a operação MUST falhar atomicamente sem gravar ou enviar arquivo parcial.
- **FR-007**: Na exportação local da base Horizon (tanto Horizon v2 quanto Horizon legado), o sistema MUST gerar e gravar o arquivo irmão com nome fixo `exports_parquet.zip` no mesmo diretório do arquivo ZIP JSON escolhido, sempre derivado dos bytes recém-exportados, e informar o caminho de ambos no resumo de exportação.
- **FR-008**: No envio direto de pacote ZIP do Horizon para o GitHub, o sistema MUST gerar `exports_parquet.zip` a partir do `exports_canonical.zip` recém-exportado e publicar ambos no **mesmo commit** no mesmo diretório (`<dir>/exports_canonical.zip` e `<dir>/exports_parquet.zip`), preservando intacto o fluxo de envio de curadoria (`data/curation/horizon_curations.json`) no `horizon_v2`.
- **FR-009**: Toda tabela lida de volta do `exports_parquet.zip` (decodificando `json_columns` quando presentes) MUST equivaler exatamente às linhas e valores do JSON de origem na mesma ordem.

### Key Entities *(include if feature involves data)*

- **Pacote Canônico JSON (`exports_canonical.zip`)**: Fonte única para derivação do pacote Parquet na mesma rodada de exportação.
- **Pacote Parquet (`exports_parquet.zip`)**: Arquivo ZIP determinístico no layout da spec 038 do `horizon_etl` contendo membros `.parquet` (`zstd`), `.cols.json`, `.meta.json` e `.json` pass-through da raiz.
- **Resumo de Exportação (`ExportSummary`)**: Resumo retornado ao usuário incluindo o caminho do `exports_canonical.zip` e o caminho do `exports_parquet.zip` gerado ao lado.

## Assumptions

- O projeto `horizon_v2` mantém o envio padrão de curadoria (`data/curation/horizon_curations.json` — Issue #7); quando o usuário exporta localmente na aba Horizon (v2 ou legado) ou envia o pacote ZIP direto ao GitHub (Horizon legado), o `exports_parquet.zip` é gerado e publicado junto no mesmo commit.
- O nome do arquivo Parquet irmão no mesmo diretório é sempre `exports_parquet.zip` (conforme exigido pelo `sync-etl-data.sh` e `sync-etl-data.yml` do `horizon_dashboard`).
- A conversão em Rust produz arquivos Parquet padrão Apache Arrow/Parquet com compressão `zstd`, legíveis tanto por `pyarrow` (`horizon_etl`) quanto por `hyparquet` + `hyparquet-compressors` (`horizon_dashboard`).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% das tabelas, grafos, tabelas embrulhadas e arquivos pass-through da raiz de `exports_canonical.zip` são convertidos para `exports_parquet.zip` com paridade exata de nomes de arquivos, linhas e valores ao ler de volta.
- **SC-002**: 100% das execuções repetidas sobre o mesmo `exports_canonical.zip` produzem arquivos `exports_parquet.zip` idênticos byte a byte.
- **SC-003**: 100% dos envios diretos de pacote ZIP do Horizon ao GitHub publicam `exports_canonical.zip` e `exports_parquet.zip` no mesmo diretório e no mesmo commit atômico, com 0 envios parciais em caso de falha.
- **SC-004**: 100% dos arquivos internos e o pacote `exports_parquet.zip` final respeitam o teto de 100 MB e compressão `zstd`.
