# Contract: Mapeamento de `horizon_id` em `initiatives` e `advisorships`

**Feature**: `051-fix-initiatives-advisorships-horizon-id` (Issue #14)  
**Date**: 2026-12-10  
**Spec**: [spec.md](./spec.md)

## 1. `registry::EntityDef::horizon_lookup_entity_types(&self)`

- Retorna `&'static [&'static str]` com os tipos de entidade consultados em `horizon_ids_canonical.json`:
  - `hv2_initiatives` → `&["initiative", "advisorship"]`
  - `hv2_advisorships` → `&["initiative"]`
  - Demais tabelas com `horizon_id` → `&[entity_type]`

## 2. `import::import_horizon_v2_archive`

- Para cada linha em `hv2_*` com `horizon_id`, percorre `def.horizon_lookup_entity_types()` em ordem até encontrar `(lookup_type, id)` no catálogo.
- Apenas registros sem correspondência após todas as tentativas entram no `HorizonIdImportReport`.

## 3. `curation_domain::apply_set_field_edit`

- Calcula `effective_entity_type = entity_type_from_horizon_id(&horizon_id).unwrap_or(table_entity_type)`.
- Se `effective_entity_type == "advisorship"`:
  - Atualiza os campos alterados diretamente na tabela local `hv2_*`.
  - Não exige `reason` e não insere operação em `hv2_curation_operations`.
- Se `effective_entity_type == "initiative"` (inclusive quando editado pela rota `advisorships`):
  - Grava operação `set_field` com `entity_type = "initiative"` (exigindo `reason`).

## 4. `EntityForm.jsx`

- Quando `showHorizonId` está ativo e `horizonId` começa com `advisorship:`:
  - Exibe banner informativo explicando que orientações (`advisorship`) são salvas apenas localmente e ainda não são enviadas ao Horizon ETL.
  - Não exige nem exibe o campo obrigatório `Motivo da correção (reason)`.
