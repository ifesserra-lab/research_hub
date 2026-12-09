# Implementation Plan: Leitura de `curation_report.json` e Reaplicação Local de Operações Pendentes/Enviadas

**Branch**: `048-curation-report-reapply` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/048-curation-report-reapply/spec.md` (Issue #8 — Curadoria como fonte de verdade 5/5)

## Summary

Fechar o ciclo de curadoria como fonte de verdade na importação de `exports_canonical.zip` da aba Horizon (`horizon_v2`): ler `curation_report.json` da raiz do pacote ZIP (quando presente), atualizar o status de cada operação `sent` por `op_id` (`applied`, `already_matched`, `conflict` com `source_value`, `invalid` com `reason`, `missing_record`, `superseded`), atualizar e propagar `resolved_horizon_id` (aliases resolvidos) para operações abertas, reaplicar automaticamente na base local em ordem cronológica todas as operações `pending`, `sent` e `conflict` (`set_field` escalar/relacional e `merge`), retornar `curation_report` no `ImportSummary` e exibir os detalhes de revisão (`source_value` / `reason`) e novos filtros em `CurationOperationsPage.jsx`.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `rusqlite = "0.32"`, `serde_json = "1.0"`, `zip = "2"`, `tauri = "2.11.3"` — **nenhuma nova dependência e nenhuma nova migração SQLite**  
**Storage**: Reuso direto de `hv2_curation_operations` (migração `011`)  
**Testing**: `cargo test` (unitários em `curation_domain.rs` e integração de ZIP em `import.rs`) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Reconciliação e reaplicação local concluídas em <50 ms durante o `import_horizon_v2_archive`  
**Constraints**: Importação nunca falha por ausência de `curation_report.json`, `op_id` desconhecido ou `horizon_id` ausente na reaplicação; Horizon legado, SRC, Egressos e Egressos — Dados 100% intocados  
**Scale/Scope**: Extensão de `curation_domain.rs`, `import.rs`, `CurationOperationsPage.jsx`, `SyncPanel.jsx` e `DataControlCenter.jsx`

## Constitution Check

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes escritos primeiro para reconciliação de `curation_report.json`, propagação de alias, reaplicação `set_field`/`merge`, integração no ZIP em `import.rs` e UI em `Vitest`. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Horizon legado, SRC e Egressos permanecem 100% inalterados (`curation_report = None` no legado). |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Cobertura automatizada completa cobrindo todos os 6 outcomes, aliases e reaplicação em `cargo test` e `Vitest`. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Curador visualiza imediatamente conflitos (`source_value`) e rejeições (`reason`) sem inspecionar arquivos JSON manualmente. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | Processamento 100% local e offline sobre o ZIP importado e SQLite único. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Parsing de `curation_report.json`, atualização de status, propagação de aliases e reaplicação local residem integralmente em `src-tauri/src/`. |

## Project Structure

### Documentation (this feature)

```text
specs/048-curation-report-reapply/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── curation-report-reapply.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/src/
├── curation_domain.rs          # CurationImportSummary, CurationStatusCounts expandido, reconcile_and_reapply_after_import
└── import.rs                   # Leitura de curation_report.json na raiz do ZIP e chamada de reconcile_and_reapply_after_import em import_horizon_v2_archive

frontend/src/components/
├── CurationOperationsPage.jsx  # Novos filtros de status + exibição de report_source_value (conflict) e report_reason (invalid)
├── SyncPanel.jsx               # Exibição opcional do resumo de reconciliação (summary.curation_report)
└── DataControlCenter.jsx       # Exibição opcional do resumo de reconciliação (summary.curation_report)
```

## Complexity Tracking

Nenhuma violação da constituição a justificar.
