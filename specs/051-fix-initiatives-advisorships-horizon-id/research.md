# Research: Correção de Mapeamento de `horizon_id` em `initiatives` e `advisorships`

**Feature**: `051-fix-initiatives-advisorships-horizon-id` (Issue #14)  
**Date**: 2026-12-10  
**Spec**: [spec.md](./spec.md)

## R1. Ordem de busca de `entity_type` em `horizon_ids_canonical.json` (`registry.rs` + `import.rs`)

- **Decision**: Adicionar `EntityDef::horizon_lookup_entity_types(&self) -> &'static [&'static str]` em `src-tauri/src/registry.rs`:
  - `"hv2_initiatives"` → `&["initiative", "advisorship"]` (procura primeiro como `initiative` e, se ausente, faz fallback para `advisorship`).
  - `"hv2_advisorships"` → `&["initiative"]` (cada linha é um projeto cujo `id` é o da iniciativa-projeto).
  - Demais tabelas com `horizon_id` → slice unitário com `horizon_entity_type()`.
  Em `src-tauri/src/import.rs`, iterar `def.horizon_lookup_entity_types()` ao consultar `horizon_ids_catalog.get(&(lookup_type.to_string(), id))`.
- **Rationale**: Elimina os 12.199 falsos avisos de linhas sem `horizon_id` (`12.009` orientações em `initiatives` + `190` linhas de `advisorships`), preservando o relatório de ausências apenas para registros genuinamente ausentes do catálogo (ex.: 1 linha de `advisorships`).
- **Alternatives considered**:
  - Alterar `horizon_ids_canonical.json` no `horizon_etl`: rejeitado pela Issue #14, pois `initiatives` e `advisorships` compartilham a mesma origem no ETL sem colisão de IDs.

## R2. Derivação do `entity_type` real a partir do `horizon_id` (`curation_domain.rs`)

- **Decision**: Adicionar `entity_type_from_horizon_id(horizon_id: &str) -> Option<&str>` extraindo o prefixo antes de `:` (`initiative:...` → `"initiative"`, `advisorship:...` → `"advisorship"`), com fallback para `def.horizon_entity_type()`.
- **Rationale**: Garante que edições em projetos exibidos em `hv2_advisorships` gravem `entity_type = "initiative"` em `hv2_curation_operations`, sem necessidade de nova migração SQLite para armazenar uma coluna extra.

## R3. Edições locais em registros `advisorship:...` (Clarificação Q1)

- **Decision**: Quando o `effective_entity_type` do registro editado for `"advisorship"`, `apply_set_field_edit` atualiza apenas a linha local em `hv2_*` sem exigir `reason` e sem inserir registro em `hv2_curation_operations`. No front-end (`EntityForm.jsx`), quando `horizonId` começar com `"advisorship:"`, exibir um aviso em destaque informando que orientações/bolsas (`advisorship`) são salvas apenas localmente e ainda não são enviadas ao `horizon_etl`, ocultando/dispensando a obrigatoriedade do motivo (`reason`).
- **Rationale**: Atende diretamente à Clarificação Q1 e impede a geração de operações condenadas a retornar `invalid` ("horizon_id is not a initiative") no `horizon_etl`.

## R4. Resolução cruzada `initiatives` ↔ `advisorships` por `horizon_id`

- **Decision**: Expandir `find_hv2_row_id_by_horizon_id` em `curation_domain.rs` para também testar `"initiatives"` e `"advisorships"` quando `entity_type` for `"initiative"` ou `"advisorship"` (análogo ao fallback já existente entre `"researchers"` e `"students"` para `"person"`).
- **Rationale**: Garante que reaplicações pós-importação e buscas por `horizon_id` encontrem o registro mesmo se a rota de origem diferir.
