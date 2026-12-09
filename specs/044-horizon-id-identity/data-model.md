# Data Model: Identidade Estável por `horizon_id` nos Registros do Horizon

**Feature**: `044-horizon-id-identity` (Issue #4 — Curadoria como fonte de verdade 1/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Alterações de Schema SQLite (`010_horizon_v2_horizon_id.sql`)

Todas as 15 tabelas isoladas do Horizon v2 recebem a coluna `horizon_id TEXT` (anulável) e um índice não-único `idx_hv2_<entidade>_horizon_id`:

| Tabela SQLite (`hv2_*`) | `entity_type` em `horizon_ids_canonical.json` | Coluna adicionada | Índice criado |
|-------------------------|-----------------------------------------------|-------------------|---------------|
| `hv2_researchers` | `person` | `horizon_id TEXT` | `idx_hv2_researchers_horizon_id` |
| `hv2_students` | `person` | `horizon_id TEXT` | `idx_hv2_students_horizon_id` |
| `hv2_articles` | `article` | `horizon_id TEXT` | `idx_hv2_articles_horizon_id` |
| `hv2_research_groups` | `research_group` | `horizon_id TEXT` | `idx_hv2_research_groups_horizon_id` |
| `hv2_initiatives` | `initiative` | `horizon_id TEXT` | `idx_hv2_initiatives_horizon_id` |
| `hv2_advisorships` | `advisorship` | `horizon_id TEXT` | `idx_hv2_advisorships_horizon_id` |
| `hv2_awards` | `award` | `horizon_id TEXT` | `idx_hv2_awards_horizon_id` |
| `hv2_campuses` | `campus` | `horizon_id TEXT` | `idx_hv2_campuses_horizon_id` |
| `hv2_organizations` | `organization` | `horizon_id TEXT` | `idx_hv2_organizations_horizon_id` |
| `hv2_fellowships` | `fellowship` | `horizon_id TEXT` | `idx_hv2_fellowships_horizon_id` |
| `hv2_proficiencies` | `proficiency` | `horizon_id TEXT` | `idx_hv2_proficiencies_horizon_id` |
| `hv2_professional_activities` | `professional_activity` | `horizon_id TEXT` | `idx_hv2_professional_activities_horizon_id` |
| `hv2_knowledge_areas` | `knowledge_area` | `horizon_id TEXT` | `idx_hv2_knowledge_areas_horizon_id` |
| `hv2_languages` | `language` | `horizon_id TEXT` | `idx_hv2_languages_horizon_id` |
| `hv2_research_productions` | `research_production` | `horizon_id TEXT` | `idx_hv2_research_productions_horizon_id` |

Tabelas legadas (`researchers`, `students`, etc.) e tabelas de outros domínios (`src_*`, `egressos_*`, `listagens_*`) permanecem **inalteradas**.

## 2. Catálogo de Entrada (`horizon_ids_canonical.json`)

```json
{
  "rule_version": 1,
  "generated_at": "2026-12-05T11:02:59Z",
  "ids": [
    {
      "entity_type": "person",
      "id": 42,
      "horizon_id": "person:lattes:0059221043399777",
      "rule": "...",
      "natural_key": "...",
      "parent_horizon_id": null
    }
  ]
}
```

- **Chave de junção**: `(entity_type: String, id: i64)` → `horizon_id: String`.
- **Regras de validação**:
  - Se `horizon_ids_canonical.json` existir no ZIP, seu JSON deve ser válido (objeto com array `ids` ou array raiz); entradas com `entity_type`, `id` inteiro e `horizon_id` não vazio entram no mapa. JSON corrompido/inválido aborta a importação com erro claro antes de alterar o banco.
  - Se `horizon_ids_canonical.json` não existir no ZIP, a importação prossegue com `catalog_present = false` e todas as linhas importadas são contabilizadas no relatório de ausências.

## 3. Estruturas de Diagnóstico da Importação (`ImportSummary`)

```text
HorizonIdImportReport {
  catalog_present: bool,                  // true se horizon_ids_canonical.json foi encontrado no ZIP
  total_missing: usize,                   // total exato de linhas das 15 tabelas sem horizon_id
  by_table: Vec<MissingHorizonIdByTable>, // apenas tabelas com missing > 0
  sample: Vec<MissingHorizonIdItem>,      // amostra detalhada, máx. 100 itens
  omitted: usize,                         // total_missing.saturating_sub(sample.len())
}

MissingHorizonIdByTable {
  table: String,        // nome canônico da tabela (ex.: "researchers")
  entity_type: String,  // entity_type esperado (ex.: "person")
  missing: usize,       // contagem exata nessa tabela
}

MissingHorizonIdItem {
  table: String,          // nome canônico da tabela
  entity_type: String,    // entity_type esperado
  id: i64,                // id numérico da linha no ZIP
  label: Option<String>,  // valor da search_column (nome/título), quando presente
}
```

## 4. Regras de Integridade e Ciclo de Vida

- **Imutabilidade via edição**: `horizon_id` é preenchido exclusivamente pela importação a partir de `horizon_ids_canonical.json`; chamadas `hv2_update` ignoram qualquer tentativa de alterar `horizon_id`.
- **Criação manual**: registros inseridos manualmente via `hv2_create` podem ter `horizon_id = NULL`.
- **Consulta por identidade estável**:
  - `hv2_get_by_horizon_id(conn, route, horizon_id)` localiza o registro pela coluna `horizon_id` na tabela `hv2_*` da rota.
  - `hv2_resolve_by_horizon_id(conn, entity_type, horizon_id)` percorre as tabelas `hv2_*` associadas ao `entity_type` (ex.: `person` → `hv2_researchers`, `hv2_students`) e retorna o registro correspondente, preparando a base para as Issues #5, #6, #7 e #8.
