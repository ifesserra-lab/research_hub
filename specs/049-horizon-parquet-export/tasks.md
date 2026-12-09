# Tasks: Exportação do Horizon em Parquet (`exports_parquet.zip` — Spec 038)

**Input**: Design documents from `specs/049-horizon-parquet-export/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/horizon-parquet-export.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, escrever os testes primeiro (red) e implementar até passarem (green).

**Organization**: Tasks agrupadas por User Story (`US1` → `US2` → `US3` → Polish).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Paralelizável (arquivos distintos)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)

---

## Phase 1: Setup (Baseline)

- [X] T001 Confirmar baseline limpa em `049-horizon-parquet-export` e registrar `pub mod parquet_export;` em `src-tauri/src/lib.rs`

---

## Phase 2: User Story 1 — Conversor Spec 038 (`exports_canonical.zip` → `exports_parquet.zip`) (Priority: P1) 🎯 MVP

**Goal**: Converter qualquer `exports_canonical.zip` em um `exports_parquet.zip` determinístico byte a byte no layout exato da spec 038 do `horizon_etl` (apenas arquivos da raiz; listas de objetos, grafos `nodes`/`edges`, tabelas embrulhadas `ids`/`aliases`/`documents` e pass-through; tipagem estrita Arrow/Parquet + `json_columns` UTF-8 `ensure_ascii=False`; compressão `zstd`; limite de 100 MB por arquivo e pacote; falha atômica).

**Independent Test**: Executar os testes unitários em `src-tauri/src/parquet_export.rs` validando layout completo, round-trip lendo de volta todos os tipos de coluna, exclusão de subdiretórios, determinismo byte a byte, compressão `zstd`, limite de 100 MB e erro atômico em JSON malformado.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T002 [P] [US1] Escrever testes em `src-tauri/src/parquet_export.rs` cobrindo layout completo da spec 038 (lista de objetos normal e vazia `[]`, grafo `graph.nodes`/`graph.edges` + `.meta.json`, tabelas embrulhadas `horizon_ids_canonical`/`horizon_id_aliases_canonical`/`source_document_states_canonical` + `.meta.json`, pass-through de `export_manifest.json`/`curation_report.json`/marts e exclusão de subdiretórios como `research_group_relationship_graphs/` e `project_sigpesq_files_json/`)
- [X] T003 [P] [US1] Escrever testes em `src-tauri/src/parquet_export.rs` cobrindo inferência de tipos + round-trip Parquet (`int64` nullable, `float64` com mistura int+float, `utf8`, `bool`, `null` fora de `json_columns`, aninhado/misto em `json_columns` com UTF-8 sem escape ASCII), compressão `zstd`, determinismo byte a byte, limite de 100 MB (`build_parquet_archive_with_limit`) e falha atômica em JSON inválido

### Implementation for User Story 1

- [X] T004 [US1] Implementar `src-tauri/src/parquet_export.rs` com `PARQUET_ARCHIVE_FILENAME = "exports_parquet.zip"`, `MAX_PARQUET_BYTES = 100 * 1024 * 1024`, inferência/serialização de colunas Arrow/Parquet (`zstd`), classificação de membros da raiz (tabelas embrulhadas, grafos, tabelas, pass-through), ordenação + timestamp fixo no ZIP para determinismo byte a byte e validação atômica do teto de 100 MB

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml --lib parquet_export::` passando 100%.

---

## Phase 3: User Story 2 — Exportação Local Dupla (`exports_canonical.zip` + `exports_parquet.zip`) (Priority: P1)

**Goal**: Na exportação local da aba Horizon (Horizon v2 e Horizon legado), gerar `exports_parquet.zip` a partir do `exports_canonical.zip` recém-criado antes de gravar no disco, salvar ambos no mesmo diretório (nome fixo `exports_parquet.zip`) e exibir ambos no resumo de exportação.

**Independent Test**: Testar `write_dual_export_to_disk` em `src-tauri/src/export.rs` (sucesso gravando ambos os arquivos e falha atômica sem gravar arquivo parcial) e validar a exibição de `parquet_path` em `DataControlCenter.jsx`.

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T005 [P] [US2] Escrever teste unitário em `src-tauri/src/export.rs` validando `write_dual_horizon_export` (grava `<chosen>.zip` e `exports_parquet.zip` no mesmo diretório com falha atômica caso a geração Parquet falhe)
- [X] T006 [P] [US2] Escrever teste em `frontend/tests/unit/DataControlCenter.test.jsx` (ou verificar/criar se ausente) confirmando exibição de `parquet_path` junto a `path` no resumo da exportação local

### Implementation for User Story 2

- [X] T007 [US2] Adicionar `parquet_path: Option<String>` em `ExportSummary` e implementar helper `write_dual_horizon_export` em `src-tauri/src/export.rs`
- [X] T008 [US2] Atualizar `export_canonical_zip` e `export_horizon_v2_zip` em `src-tauri/src/commands.rs` para usar `write_dual_horizon_export` e retornar `parquet_path`
- [X] T009 [P] [US2] Atualizar `frontend/src/components/DataControlCenter.jsx` para exibir `parquet_path` junto ao resumo da exportação local

**Checkpoint**: `cargo test --lib export::` e testes front-end de `DataControlCenter` passando 100%.

---

## Phase 4: User Story 3 — Envio Atômico Duplo ao GitHub (`exports_canonical.zip` + `exports_parquet.zip`) (Priority: P1)

**Goal**: No envio direto de pacote ZIP do Horizon (`project == "horizon"`), gerar `exports_parquet.zip` a partir do `exports_canonical.zip` recém-exportado e publicar ambos no **mesmo commit** e no **mesmo diretório** (`<dir>/exports_canonical.zip` e `<dir>/exports_parquet.zip`), falhando atomicamente antes de qualquer escrita remota em caso de erro ou excesso de 100 MB, e mantendo `horizon_v2` (`data/curation/horizon_curations.json`) 100% intocado.

**Independent Test**: Via `wiremock` em `src-tauri/tests/sync_github.rs`, confirmar que `upload_horizon_dual_export_with_options` envia 2 blobs (`exports_canonical.zip` e `exports_parquet.zip`) em uma única tree/commit no diretório pai configurado (tanto em subdiretório `data/exports/` quanto na raiz) e aborta antes de qualquer blob em caso de erro ou limite excedido.

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T010 [P] [US3] Escrever testes de integração com `wiremock` em `src-tauri/tests/sync_github.rs` cobrindo `upload_horizon_dual_export_with_options` (subdiretório `data/exports/` e raiz, commit único com 2 arquivos no mesmo diretório, e bloqueio antes de qualquer chamada HTTP se exceder limite de tamanho)

### Implementation for User Story 3

- [X] T011 [US3] Implementar `upload_horizon_dual_export_with_options` em `src-tauri/src/sync_github.rs` (derivando diretório pai e nomes de `cfg.path` e delegando a `upload_directory_with_branch` para commit único atômico)
- [X] T012 [US3] Atualizar `sync_upload` para `project == "horizon"` em `src-tauri/src/commands.rs` gerando `parquet_bytes = parquet_export::build_parquet_archive(&canonical_bytes)?` e chamando `upload_horizon_dual_export_with_options` (mantendo `horizon_v2` em `upload_horizon_v2_curation_with_options`)

**Checkpoint**: `cargo test --test sync_github` passando 100%.

---

## Phase 5: Polish & Cross-Cutting Concerns

- [X] T013 Executar build de produção do front-end (`npm --prefix frontend run build`) e confirmar 0 erros no `astro check`
- [X] T014 Executar suíte completa de testes front-end (`npm --prefix frontend test -- --run`) e Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) confirmando 100% de aprovação sem regressões
- [X] T015 Validar todos os cenários do `specs/049-horizon-parquet-export/quickstart.md`
