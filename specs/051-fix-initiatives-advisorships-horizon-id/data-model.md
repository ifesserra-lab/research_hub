# Data Model: Correção de Mapeamento de `horizon_id` em `initiatives` e `advisorships`

**Feature**: `051-fix-initiatives-advisorships-horizon-id` (Issue #14)  
**Date**: 2026-12-10  
**Spec**: [spec.md](./spec.md)

Nenhuma nova migração SQLite é necessária.

## 1. Busca no Catálogo `horizon_ids_canonical.json`

| Tabela local | `horizon_lookup_entity_types()` | Exemplo de `horizon_id` associado |
|---|---|---|
| `hv2_initiatives` | `["initiative", "advisorship"]` | `initiative:sigpesq-pj:3521` (projeto) ou `advisorship:sigpesq-pt:5016-2210` (orientação) |
| `hv2_advisorships` | `["initiative"]` | `initiative:sigpesq-pj:3521` (projeto pai) |
| Demais `hv2_*` | `[horizon_entity_type()]` | Inalterado |

## 2. Derivação do `entity_type` Real na Curadoria

Dado um `horizon_id` gravado na linha:
- Prefixo antes do primeiro `:` (não vazio) → `effective_entity_type`.
- Caso contrário → fallback para `def.horizon_entity_type()`.

| `effective_entity_type` | Comportamento ao editar na aba Horizon | Grava em `hv2_curation_operations`? | `reason` obrigatório? |
|---|---|---|---|
| `"initiative"` | Edita linha local + grava/consolida `set_field` | **Sim** (`entity_type = "initiative"`) | **Sim** |
| `"advisorship"` | Edita apenas a linha local (aviso na UI) | **Não** | **Não** |
| Demais tipos aceitos | Inalterado | **Sim** | **Sim** |
