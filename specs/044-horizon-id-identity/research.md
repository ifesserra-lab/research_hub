# Research: Identidade Estável por `horizon_id` nos Registros do Horizon

**Feature**: `044-horizon-id-identity` (Issue #4 — Curadoria como fonte de verdade 1/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## R1. Estrutura real de `horizon_ids_canonical.json` no `horizon_etl`

- **Decision**: Ler `horizon_ids_canonical.json` na raiz de `exports_canonical.zip` suportando o formato encapsulado padrão `{"rule_version": ..., "generated_at": ..., "ids": [{"entity_type": "...", "id": 123, "horizon_id": "...", ...}]}` (e fallback para array raiz `[...]`), indexando em memória como `HashMap<(String, i64), String>`.
- **Rationale**: Verificado diretamente no `exports_canonical.zip` publicado em `ifesserra-lab/horizon_etl/data/exports/exports_canonical.zip`: o arquivo contém 78.209 entradas dentro de `ids`, com 20 `entity_type` distintos (`academic_education`, `advisorship`, `article`, `award`, `campus`, `education_type`, `fellowship`, `initiative`, `initiative_type`, `knowledge_area`, `language`, `organization`, `person`, `production_type`, `professional_activity`, `proficiency`, `research_group`, `research_production`, `role`, `team`). Todas as 15 tabelas `hv2_*` mapeiam exatamente para um desses `entity_type`, sendo que tanto `hv2_researchers` quanto `hv2_students` mapeiam para `person`.
- **Alternatives considered**:
  - Inferir `entity_type` apenas singularizando o nome da tabela: rejeitado porque `hv2_researchers` e `hv2_students` ambos correspondem a `person` (e não a `researcher`/`student`). Um mapeamento explícito em `registry.rs` elimina qualquer ambiguidade.

## R2. Migração de schema SQLite para as 15 tabelas `hv2_*`

- **Decision**: Adicionar a migração `src-tauri/migrations/010_horizon_v2_horizon_id.sql` (registrada em `MIGRATIONS` em `src-tauri/src/db.rs`, elevando `PRAGMA user_version` para `10`), executando `ALTER TABLE hv2_<entidade> ADD COLUMN horizon_id TEXT;` e `CREATE INDEX IF NOT EXISTS idx_hv2_<entidade>_horizon_id ON hv2_<entidade> (horizon_id);` para todas as 15 tabelas `hv2_*`.
- **Rationale**:
  - Segue o padrão já estabelecido nas migrações `001`–`009` do projeto (em especial `006_person_linkedin_url.sql`).
  - Atualiza bases existentes automaticamente na inicialização (`db::migrate`) sem perda de dados (FR-009).
  - Não aplica `UNIQUE` nem `NOT NULL` em nível de coluna porque registros criados manualmente ou importados de pacotes antigos sem `horizon_ids_canonical.json` podem ter `horizon_id IS NULL`. O índice `idx_hv2_*_horizon_id` garante busca rápida por `horizon_id` tanto em `hv2_get_by_horizon_id` quanto nas futuras operações das Issues #5–#8.
- **Alternatives considered**:
  - Tabela separada `hv2_horizon_ids(table_name, row_id, horizon_id)`: rejeitado porque complicaria toda consulta CRUD, busca e exibição de detalhe com `LEFT JOIN` em 15 tabelas, enquanto a Issue #4 pede explicitamente gravar o `horizon_id` em cada linha das tabelas `hv2_*`.

## R3. Proteção da exportação canônica e somente-leitura de `horizon_id`

- **Decision**:
  - Incluir `"horizon_id"` na lista `columns` de cada uma das 15 entradas de `HORIZON_V2_ENTITIES` em `src-tauri/src/registry.rs`, mantendo `ENTITIES` (Horizon legado) intocado.
  - Em `src-tauri/src/export.rs`, garantir que o caminho degradado (sem `original.zip`) também exclua `horizon_id` ao gerar `*_canonical.json` (no caminho normal com `original.zip`, a interseção com `orig_order` já exclui qualquer coluna ausente do JSON original).
  - Em `src-tauri/src/crud.rs` (`hv2_update`), filtrar `"horizon_id"` do payload de atualização para que edições do usuário nunca sobrescrevam o `horizon_id` atribuído pelo ETL.
- **Rationale**: Cumpre FR-007 (somente leitura na UI/backend) e FR-010 (zero corrupção de `*_canonical.json` e zero impacto no Horizon legado).
- **Alternatives considered**:
  - Manter `horizon_id` fora de `EntityDef.columns`: rejeitado porque exigiria lógica paralela em `crud.rs` para projetar `horizon_id` em `hv2_get` e `hv2_list`, violando a regra de `AGENTS.md` de concentrar metadados de entidade em `registry.rs`.

## R4. Busca por `horizon_id` em `crud.rs`

- **Decision**: Em `list_with_def` (`src-tauri/src/crud.rs`), quando `def.has_horizon_id()` for verdadeiro, estender a cláusula `WHERE` de busca para incluir `OR horizon_id LIKE ?<n> ESCAPE '\'` usando o mesmo padrão `escape_like` já existente (`%term%`).
- **Rationale**:
  - `LIKE` no SQLite já é case-insensitive para ASCII (e todos os `horizon_id` usam ASCII: `person:lattes:...`, `campus:serra`, hashes hexadecimais).
  - `escape_like` já escapa `\`, `%` e `_`; caracteres como `:`, `/` e `-` presentes em `horizon_id` são tratados literalmente pelo SQLite sem erro de sintaxe.
  - Preserva 100% do comportamento de relevância e busca numérica por `id` (SEP-030) e funciona tanto em entidades com `search_column` quanto sem `search_column`.
- **Alternatives considered**:
  - Criar um campo de busca separado para `horizon_id`: rejeitado por adicionar atrito na interface quando a barra de busca unificada já resolve nome, `id` numérico e `horizon_id`.

## R5. Relatório de registros sem `horizon_id` no `ImportSummary`

- **Decision**: Estender `ImportSummary` (`src-tauri/src/import.rs`) com `#[serde(skip_serializing_if = "Option::is_none")] pub horizon_id_report: Option<HorizonIdImportReport>`, preenchido exclusivamente em `import_horizon_v2_archive`. O relatório contém `catalog_present: bool`, `total_missing: usize`, `by_table: Vec<MissingHorizonIdByTable>`, `sample: Vec<MissingHorizonIdItem>` (limitado a `MAX_MISSING_HORIZON_ID_SAMPLE = 100`) e `omitted: usize`.
- **Rationale**:
  - Atende exatamente à clarificação Q1 (prosseguir com aviso se `horizon_ids_canonical.json` estiver ausente) e Q3 (totais exatos por entidade + amostra de até 100 itens + contagem de omitidos).
  - Funciona de forma idêntica nos dois caminhos de importação do Horizon v2: upload manual de ZIP (`DataControlCenter.jsx` via `import_horizon_v2_zip`) e download do GitHub (`SyncPanel.jsx` via `sync_download`).
- **Alternatives considered**:
  - Retornar todas as linhas sem limite: rejeitado (em um ZIP antigo sem `horizon_ids_canonical.json`, seriam ~30.000 itens no IPC e na DOM do React).
