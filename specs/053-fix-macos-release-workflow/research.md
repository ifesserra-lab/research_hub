# Research: Correção da Geração de Instalador macOS no Workflow de Release

**Feature**: `053-fix-macos-release-workflow` (Issue #15)  
**Date**: 2026-12-10

## Decisions

### R1 — Runner `macos-14` + `timeout-minutes` explícito
- **Decision**: Substituir `macos-latest` por `macos-14` na matriz de `.github/workflows/release.yml`, definir `timeout-minutes: 30` no job `test` e `timeout-minutes: 90` no job `build`, mantendo `fail-fast: false`.
- **Rationale**: `macos-14` (Apple Silicon M1) oferece compilação Rust universal (`aarch64-apple-darwin` + `x86_64-apple-darwin`) previsível e evita deriva/contenção de fila do label `macos-latest`. O `timeout-minutes: 90` garante janela ampla para compilar os dois alvos Tauri + Polars sem expirar ou ficar preso indefinidamente.
- **Alternatives considered**: Manter `macos-latest` sem timeout — rejeitado porque foi justamente o cenário que resultou em cancelamento na fila na release `v1.6.0`.

### R2 — Suporte a reexecução manual direcionada (`workflow_dispatch` com `tag` e `platform`)
- **Decision**: Adicionar dois inputs opcionais em `on.workflow_dispatch.inputs`:
  - `tag`: string opcional (`required: false`, `default: ""`) para informar uma tag já existente (ex.: `v1.6.0`).
  - `platform`: choice (`options: [all, macos, windows, linux]`, `default: "all"`).
  Nos jobs `test` e `build`, usar `ref: ${{ github.event_name == 'workflow_dispatch' && inputs.tag != '' && format('refs/tags/{0}', inputs.tag) || '' }}` em `actions/checkout@v4`. No job `build`, filtrar a matriz com `if: ${{ github.event_name != 'workflow_dispatch' || inputs.platform == 'all' || inputs.platform == '' || inputs.platform == matrix.key }}`. Em `tauri-action@v0`, resolver `tagName` e `releaseName` tanto para `refs/tags/*` quanto para `workflow_dispatch` com `inputs.tag != ''`, anexando os instaladores à release existente sem recriar/apagar assets de outras plataformas.
- **Rationale**: Permite gerar e anexar o `.dmg`/`.app` à `v1.6.0` (ou qualquer tag futura) em 1 único job macOS sem desperdiçar runners Windows/Linux e preservando 100% do comportamento de `push` de tags e de builds manuais sem tag (artifacts apenas).
- **Alternatives considered**: Criar uma nova tag `v1.6.1` ou workflow separado só para macOS — rejeitado porque duplica configuração de build e altera a versão sem necessidade.

### R3 — Validação estrutural automatizada do workflow
- **Decision**: Criar `frontend/tests/unit/releaseWorkflow.test.js` (Vitest) validando estruturalmente `.github/workflows/release.yml`: presença de `macos-14`, `universal-apple-darwin`, `timeout-minutes >= 60`, `fail-fast: false`, `workflow_dispatch.inputs.tag` e `workflow_dispatch.inputs.platform`, e preservação das entradas Windows (`windows-latest`, `msi,nsis`) e Linux (`ubuntu-latest`, `deb,rpm,appimage`).
- **Rationale**: Garante proteção automatizada contra regressões no workflow sem introduzir novas dependências no projeto.
- **Alternatives considered**: Dependência externa de linter YAML/actionlint — rejeitado para não adicionar ferramentas externas ao ambiente de CI/local.
