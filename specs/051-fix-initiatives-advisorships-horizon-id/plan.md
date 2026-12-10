# Implementation Plan: Correção de Mapeamento de `horizon_id` em `initiatives` e `advisorships`

**Branch**: `051-fix-initiatives-advisorships-horizon-id` | **Date**: 2026-12-10 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/051-fix-initiatives-advisorships-horizon-id/spec.md` (Issue #14)

## Summary

Corrigir a associação de `horizon_id` durante a importação de `exports_canonical.zip` na aba Horizon para `hv2_initiatives` (buscando primeiro `initiative` e depois `advisorship`) e `hv2_advisorships` (buscando `initiative`), derivar o `entity_type` real a partir do prefixo do `horizon_id` nas operações de curadoria e buscas cruzadas, e tratar registros `advisorship:...` como edição apenas local (sem exigir `reason` nem gravar operação em `hv2_curation_operations`), exibindo aviso explícito em `EntityForm.jsx`.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `rusqlite = "0.32"`, `serde_json = "1.0"`, `tauri = "2.11.3"` — **zero novas dependências e zero novas migrações SQLite**  
**Storage**: Reuso direto das tabelas `hv2_*` e `hv2_curation_operations`  
**Testing**: `cargo test` (`registry`, `import`, `curation_domain`) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux, Windows e macOS (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Lookup em `HashMap` O(1) durante importação de >15.000 linhas em `initiatives`  
**Constraints**: Zero falsos negativos para `initiatives`/`advisorships` presentes no catálogo; 0 operações inválidas `advisorship` gravadas na fila; manter relatório preciso de ausências reais  
**Scale/Scope**: Ajustes pontuais em `registry.rs`, `import.rs`, `curation_domain.rs` e `EntityForm.jsx`

## Constitution Check

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes para lookup multi-tipo, derivação de `entity_type`, bloqueio de fila em `advisorship` e UI escritos primeiro. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Demais entidades e importação legada permanecem 100% intocadas. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Cobertura automatizada em `cargo test` e `Vitest`. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Curador continua editando localmente `advisorship` com aviso claro, e projetos em `advisorships` passam a curar normalmente como `initiative`. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | Processamento 100% local e determinístico. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Lookup no catálogo, derivação de `entity_type` e regra de não gravar operação em `advisorship` residem em `src-tauri/src/`. |

## Project Structure

### Documentation (this feature)

```text
specs/051-fix-initiatives-advisorships-horizon-id/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── horizon-id-mapping.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/src/
├── registry.rs                 # horizon_lookup_entity_types() para hv2_initiatives e hv2_advisorships
├── import.rs                   # Lookup com fallback usando horizon_lookup_entity_types()
└── curation_domain.rs          # entity_type_from_horizon_id(), edição local-only para advisorship e busca cruzada initiatives/advisorships

frontend/src/components/
└── EntityForm.jsx              # Aviso explícito para horizon_id advisorship:* dispensando reason obrigatório
```

## Complexity Tracking

Nenhuma violação da constituição a justificar.
