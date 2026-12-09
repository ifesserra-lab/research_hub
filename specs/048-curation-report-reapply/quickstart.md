# Quickstart: Validação de `curation_report.json` e Reaplicação Local (Issue #8 — 5/5)

**Feature**: `048-curation-report-reapply`  
**Date**: 2026-12-09  
**Contracts**: [curation-report-reapply.md](./contracts/curation-report-reapply.md) | **Data Model**: [data-model.md](./data-model.md)

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Reconciliação de `curation_report.json` (`curation_domain.rs`):**
  - Atualiza operações `sent` para todos os 6 outcomes (`applied`, `already_matched`, `conflict` com `report_source_value`, `invalid` com `report_reason`, `missing_record`, `superseded`).
  - Atualiza `horizon_id` via `resolved_horizon_id` e propaga o alias para outras operações `pending`/`sent` com o mesmo `horizon_id` antigo.
  - Ignora silenciosamente `op_id` desconhecidos e relatórios ausentes/vazios.
- **Reaplicação local (`curation_domain.rs` + `import.rs`):**
  - Ao reimportar `exports_canonical.zip` na aba Horizon, reaplica em ordem cronológica `set_field` escalar, `set_field` relacional (`campus`) e `merge` para operações `pending`, `sent` e `conflict`, preservando a visualização curada.
  - Operações com `horizon_id` inexistente no novo ZIP são contabilizadas em `reapply_skipped` sem abortar a importação.
  - Horizon legado continua sem `curation_report` e completamente intocado.

## 2. Validação do Front-end (`Vitest` + Build)

```bash
npm --prefix frontend test && npm --prefix frontend run build
```

Cenários cobertos:
- `CurationOperationsPage.test.jsx`: renderiza `report_source_value` em operações `conflict`, `report_reason` em operações `invalid` e filtros dos novos status (`invalid`, `already_matched`, etc.).
- `SyncPanel.test.jsx`: exibe resumo de reconciliação de curadoria quando `curation_report` retorna atualizações/reaplicações.
