# Tasks: Identidade Estável por `horizon_id` nos Registros do Horizon

**Input**: Design documents from `specs/044-horizon-id-identity/`  
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/horizon-id-identity.md`, `quickstart.md`

**Tests**: Obrigatórios pela Constituição do projeto (Princípio I — TDD Obrigatório). Em cada fase, os testes devem ser escritos e verificados falhando (red) antes da implementação (green).

**Organization**: Tasks agrupadas por User Story (US1 → US2 → US3) para entregas incrementais e testáveis de forma independente.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Pode rodar em paralelo (arquivos distintos, sem dependência de task incompleta)
- **[Story]**: User story correspondente (`US1`, `US2`, `US3`)
- Todos os caminhos são relativos à raiz do repositório

---

## Phase 1: Setup (Baseline)

**Purpose**: Garantir que as suítes existentes de Rust e front-end estão saudáveis antes das alterações.

- [X] T001 Executar baseline de testes Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) e front-end (`npm --prefix frontend test`) para confirmar ambiente limpo

---

## Phase 2: Foundational (Schema, Registry e Proteção da Exportação)

**Purpose**: Infraestrutura bloqueante necessária para todas as User Stories: coluna `horizon_id` + índice nas 15 tabelas `hv2_*`, mapeamento `(tabela hv2_* → entity_type)` em `registry.rs` e proteção da exportação canônica.

**⚠️ CRITICAL**: Nenhuma User Story pode começar antes da conclusão desta fase.

### Tests (TDD — Red First) ⚠️

- [X] T002 [P] Escrever testes de migração `010_horizon_v2_horizon_id.sql` em `src-tauri/src/db.rs` validando coluna `horizon_id TEXT` e índice `idx_hv2_*_horizon_id` em todas as 15 tabelas `hv2_*` (em banco novo e migrado da versão 9), preservando tabelas legadas sem `horizon_id`
- [X] T003 [P] Escrever testes de catálogo em `src-tauri/src/registry.rs` validando que todas as 15 entradas de `HORIZON_V2_ENTITIES` declaram `horizon_id`, possuem `horizon_entity_type()` preenchido (incluindo `hv2_researchers` e `hv2_students` → `"person"`) e que `ENTITIES` legado não inclui `horizon_id`
- [X] T004 [P] Escrever teste em `src-tauri/src/export.rs` validando que `build_horizon_v2_archive` não vaza a coluna `horizon_id` para arquivos `*_canonical.json` tanto com `original.zip` quanto no caminho degradado sem `original.zip`

### Implementation (Green)

- [X] T005 Criar migração `src-tauri/migrations/010_horizon_v2_horizon_id.sql` adicionando `ALTER TABLE hv2_<entidade> ADD COLUMN horizon_id TEXT;` e `CREATE INDEX IF NOT EXISTS idx_hv2_<entidade>_horizon_id ON hv2_<entidade> (horizon_id);` para todas as 15 tabelas `hv2_*`
- [X] T006 Registrar `010_horizon_v2_horizon_id.sql` em `MIGRATIONS` (elevando `PRAGMA user_version` para `10`) em `src-tauri/src/db.rs`
- [X] T007 Adicionar `"horizon_id"` às colunas das 15 entradas de `HORIZON_V2_ENTITIES`, adicionar helper `has_horizon_id(&self)` e mapeamento explícito `horizon_entity_type(&self) -> Option<&'static str>` em `src-tauri/src/registry.rs`
- [X] T008 Excluir `horizon_id` do caminho degradado (sem `original.zip`) em `read_table` de `src-tauri/src/export.rs` para garantir que `*_canonical.json` nunca receba coluna indevida

**Checkpoint**: `cargo test --manifest-path src-tauri/Cargo.toml db:: registry:: export::` passando integralmente.

---

## Phase 3: User Story 1 - Associar e persistir `horizon_id` na importação e preparar resolução por identidade (Priority: P1) 🎯 MVP

**Goal**: Ler `horizon_ids_canonical.json` durante `import_horizon_v2_archive`, gravar `horizon_id` em cada linha das 15 tabelas `hv2_*` pelo par `(entity_type, id)`, preservar imutabilidade de `horizon_id` em edições e disponibilizar consulta direta por `horizon_id`.

**Independent Test**: Importar um `exports_canonical.zip` com `horizon_ids_canonical.json`, confirmar `horizon_id` gravado nas 15 tabelas; reimportar um segundo ZIP com novos `id` numéricos para os mesmos registros e confirmar o mesmo `horizon_id`; consultar registros por `horizon_id` via `hv2_get_by_horizon_id` e `hv2_resolve_by_horizon_id`.

### Tests for User Story 1 (TDD — Red First) ⚠️

- [X] T009 [P] [US1] Escrever testes em `src-tauri/src/import.rs` cobrindo: (a) parse de `horizon_ids_canonical.json` no formato encapsulado `{"ids": [...]}` e array raiz `[...]`, (b) associação pelo par `(entity_type, id)` nas 15 tabelas (incluindo `hv2_researchers` e `hv2_students` → `person`), (c) reimportação com `id` numérico diferente mantendo o mesmo `horizon_id`, (d) rejeição com erro claro quando `horizon_ids_canonical.json` possui JSON malformado sem alterar o banco
- [X] T010 [P] [US1] Escrever testes em `src-tauri/src/crud.rs` cobrindo `hv2_get_by_horizon_id`, `hv2_resolve_by_horizon_id` (incluindo resolução de `person` em `hv2_researchers` e `hv2_students`), criação manual com `horizon_id = NULL` e imutabilidade de `horizon_id` em `hv2_update`
- [X] T011 [P] [US1] Escrever teste de rota IPC `GET /horizon-v2/:route/by-horizon-id?horizon_id=...` em `frontend/tests/unit/api.test.js`

### Implementation for User Story 1

- [X] T012 [US1] Implementar leitor `parse_horizon_ids_catalog` e gravação da coluna `horizon_id` durante `import_horizon_v2_archive` em `src-tauri/src/import.rs` (sem alterar o fluxo de `import_archive` do Horizon legado)
- [X] T013 [US1] Implementar `hv2_get_by_horizon_id`, `hv2_resolve_by_horizon_id` e ignorar `"horizon_id"` no payload de `hv2_update` em `src-tauri/src/crud.rs`
- [X] T014 [US1] Expor comando Tauri `hv2_get_by_horizon_id` em `src-tauri/src/commands.rs` e registrá-lo em `src-tauri/src/lib.rs`
- [X] T015 [US1] Adicionar rota `GET /horizon-v2/:route/by-horizon-id` invocando `hv2_get_by_horizon_id` em `frontend/src/services/api.js`

**Checkpoint**: User Story 1 (MVP) completa e verificável de forma independente com `cargo test` e `npm --prefix frontend test`.

---

## Phase 4: User Story 2 - Exibir `horizon_id` nos detalhes e permitir busca por `horizon_id` (Priority: P2)

**Goal**: Permitir busca exata e parcial (case-insensitive) por `horizon_id` nas 15 listagens do Horizon v2 e exibir o `horizon_id` somente leitura com ação de cópia rápida na tela de detalhe (sem adicioná-lo como coluna nas tabelas de listagem).

**Independent Test**: Buscar por `horizon_id` completo e parcial (incluindo `:`, `/` e `-`) via `hv2_list` e confirmar retorno correto sem quebrar busca por nome ou `id`; abrir um registro no `EntityForm` do Horizon v2 e verificar exibição somente leitura do `horizon_id` com botão de copiar (e indicação clara quando ausente).

### Tests for User Story 2 (TDD — Red First) ⚠️

- [X] T016 [P] [US2] Escrever testes em `src-tauri/src/crud.rs` validando busca por `horizon_id` exato e parcial (incluindo caracteres `:`, `/`, `-`, `%` e `_` escapados), em entidades com e sem `search_column`, preservando busca por `id` numérico e por texto e sem afetar tabelas legadas
- [X] T017 [P] [US2] Escrever testes em `frontend/tests/unit/EntityForm.test.jsx` validando: (a) exibição de bloco somente leitura `Horizon ID` com botão de copiar quando `showHorizonId` está ativo e `horizon_id` presente, (b) indicação `"Sem horizon_id associado"` quando `horizon_id` é nulo/vazio, (c) ausência do bloco quando `showHorizonId` é falso (Horizon legado) ou em modo criação

### Implementation for User Story 2

- [X] T018 [US2] Estender cláusula `WHERE` de `list_with_def` em `src-tauri/src/crud.rs` para incluir `OR horizon_id LIKE ?<n> ESCAPE '\'` sempre que `def.has_horizon_id()` for verdadeiro
- [X] T019 [US2] Renderizar bloco somente leitura **Horizon ID** com fonte monoespaçada, botão **Copiar** (com feedback visual) e fallback `"Sem horizon_id associado"` em `frontend/src/components/EntityForm.jsx` quando `showHorizonId` estiver ativo em modo edição
- [X] T020 [US2] Passar `showHorizonId={apiPrefix === '/horizon-v2'}` para `EntityForm` em `frontend/src/components/EntityPage.jsx` (mantendo `EntityTable.jsx` sem coluna extra de `horizon_id`)

**Checkpoint**: User Stories 1 e 2 funcionando de forma independente com busca por `horizon_id` e exibição na tela de detalhe.

---

## Phase 5: User Story 3 - Relatar linhas importadas sem `horizon_id` ao final da importação (Priority: P2)

**Goal**: Retornar `HorizonIdImportReport` no `ImportSummary` da importação do Horizon v2 (com `catalog_present`, `total_missing`, `by_table`, `sample` limitado a 100 itens e `omitted`) e exibir o relatório de diagnóstico tanto na importação local quanto no download via GitHub.

**Independent Test**: Importar um ZIP com registros ausentes de `horizon_ids_canonical.json` (incluindo cenário com >100 ausentes e cenário sem `horizon_ids_canonical.json`), verificar `horizon_id_report` no resumo retornado e confirmar a renderização do alerta/totais/amostra em `DataControlCenter` e `SyncPanel`.

### Tests for User Story 3 (TDD — Red First) ⚠️

- [X] T021 [P] [US3] Escrever testes em `src-tauri/src/import.rs` cobrindo `horizon_id_report`: (a) 100% preenchido (`catalog_present: true`, `total_missing: 0`, `by_table: []`, `sample: []`, `omitted: 0`), (b) ausências parciais com `table`, `entity_type`, `id` e `label` corretos, (c) mais de 100 linhas ausentes validando `sample.len() == 100` e `omitted == total_missing - 100`, (d) ausência de `horizon_ids_canonical.json` no ZIP prosseguindo com `catalog_present: false`, (e) `horizon_id_report: None` no Horizon legado
- [X] T022 [P] [US3] Escrever testes de renderização do relatório de `horizon_id_report` (catálogo ausente, totais por entidade, amostra até 100 itens, contagem de omitidos e estado 100% ok) em `frontend/tests/unit/SyncPanel.test.jsx` e em teste unitário do painel `DataControlCenter` (`frontend/tests/unit/HorizonV2DataControl.test.jsx`)

### Implementation for User Story 3

- [X] T023 [US3] Adicionar structs `MissingHorizonIdItem`, `MissingHorizonIdByTable`, `HorizonIdImportReport` (constante `MAX_MISSING_HORIZON_ID_SAMPLE = 100`) e campo `horizon_id_report: Option<HorizonIdImportReport>` em `ImportSummary` em `src-tauri/src/import.rs`, populando-o em `import_horizon_v2_archive`
- [X] T024 [P] [US3] Criar componente reutilizável de exibição de `horizon_id_report` em `frontend/src/components/HorizonIdReportBanner.jsx` (aviso de catálogo ausente, totais por entidade, lista da amostra até 100 itens, contagem de omitidos e confirmação de 100% associado)
- [X] T025 [US3] Integrar `HorizonIdReportBanner` no resultado de importação local em `frontend/src/components/DataControlCenter.jsx`
- [X] T026 [US3] Integrar `HorizonIdReportBanner` no resultado de download/importação do GitHub para `project === 'horizon_v2'` em `frontend/src/components/SyncPanel.jsx`

**Checkpoint**: Todas as 3 User Stories (US1, US2, US3) completas e verificadas de forma independente.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Validação final end-to-end das suítes completas e checagem de não-regressão.

- [X] T027 Executar suíte completa Rust (`cargo test --manifest-path src-tauri/Cargo.toml`) e verificar zero warnings novos e 100% de aprovação
- [X] T028 Executar suíte completa front-end (`npm --prefix frontend test`) e build de produção do front-end (`npm --prefix frontend run build`)
- [X] T029 Validar todos os cenários descritos em `specs/044-horizon-id-identity/quickstart.md` e confirmar isolamento intacto das abas Horizon legado, SRC, Egressos e Egressos — Dados

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Sem dependências — executa primeiro.
- **Phase 2 (Foundational)**: Depende de Phase 1 — **bloqueia** US1, US2 e US3.
- **Phase 3 (US1 — P1 MVP)**: Depende de Phase 2.
- **Phase 4 (US2 — P2)**: Depende de Phase 2 (e consome `horizon_id` gravado por US1 para validação ponta a ponta, mas sua busca/UI pode ser testada isoladamente).
- **Phase 5 (US3 — P2)**: Depende de Phase 3 (`import_horizon_v2_archive` já lendo `horizon_ids_canonical.json`).
- **Phase 6 (Polish)**: Depende de US1, US2 e US3 concluídas.

### Parallel Opportunities

- **Phase 2**: T002, T003 e T004 podem ser escritos em paralelo (arquivos distintos: `db.rs`, `registry.rs`, `export.rs`).
- **Phase 3**: T009, T010 e T011 em paralelo (`import.rs`, `crud.rs`, `api.test.js`).
- **Phase 4**: T016 e T017 em paralelo (`crud.rs`, `EntityForm.test.jsx`).
- **Phase 5**: T021 e T022 em paralelo (`import.rs`, testes Vitest); após T024 (`HorizonIdReportBanner.jsx`), T025 (`DataControlCenter.jsx`) e T026 (`SyncPanel.jsx`) podem prosseguir em paralelo.

### Implementation Strategy

1. **MVP First**: Concluir Phase 1 + Phase 2 + Phase 3 (US1) → já garante `horizon_id` gravado nas 15 tabelas e resolução por identidade estável para as próximas issues.
2. **Incremental Delivery**: Adicionar Phase 4 (US2: busca + exibição no detalhe) e Phase 5 (US3: relatório de ausências pós-importação).
3. **Final Verification**: Rodar Phase 6 (`cargo test`, `npm test`, `npm run build` e checklist `quickstart.md`).
