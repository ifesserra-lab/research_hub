# Implementation Plan: Correção da Geração de Instalador macOS no Workflow de Release

**Branch**: `053-fix-macos-release-workflow` | **Date**: 2026-12-10 | **Spec**: [spec.md](file:///home/thiagodeps/researchhub_leds/research_hub/specs/053-fix-macos-release-workflow/spec.md)

**Input**: Feature specification from `/specs/053-fix-macos-release-workflow/spec.md`

## Summary

Ajustar `.github/workflows/release.yml` para eliminar cancelamentos na fila e permitir recuperar o instalador universal macOS (`.dmg`/`.app`) na release `v1.6.0` (Issue #15):
1. Trocar o runner macOS de `macos-latest` para `macos-14` mantendo `universal-apple-darwin` e `app,dmg`.
2. Definir `timeout-minutes` explícito nos jobs `test` (`30`) e `build` (`90`), preservando `fail-fast: false` e as configurações intactas de Windows e Linux.
3. Adicionar `workflow_dispatch.inputs` (`tag` opcional e `platform` com `all`/`macos`/`windows`/`linux`) para executar apenas a plataforma desejada sobre uma tag existente e anexar os assets diretamente à release correspondente (ou gerar apenas artifacts quando `tag` estiver vazia).
4. Cobrir os invariantes estruturais do workflow com teste automatizado em `frontend/tests/unit/releaseWorkflow.test.js`.

## Technical Context

**Language/Version**: GitHub Actions YAML + JavaScript (Vitest)  
**Primary Dependencies**: `actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2`, `tauri-apps/tauri-action@v0`, `actions/upload-artifact@v4`, `vitest`  
**Storage**: N/A (configuração de pipeline CI/CD)  
**Testing**: `npm --prefix frontend test -- tests/unit/releaseWorkflow.test.js` e suíte completa (`npm --prefix frontend test`, `cargo test --manifest-path src-tauri/Cargo.toml`)  
**Target Platform**: GitHub Actions (`macos-14`, `windows-latest`, `ubuntu-latest`)  
**Project Type**: desktop-app CI/CD release pipeline  
**Performance Goals**: Build macOS isolado sob `workflow_dispatch` sem recompilar Windows/Linux; `timeout-minutes: 90` no `build`  
**Constraints**: Não quebrar builds de Windows/Linux nem o comportamento padrão de `push` em tags `v*.*.*`; manter `test` como gate obrigatório  
**Scale/Scope**: 2 arquivos (`.github/workflows/release.yml` e `frontend/tests/unit/releaseWorkflow.test.js`)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. TDD Obrigatório**: PASS — teste estrutural `releaseWorkflow.test.js` será escrito primeiro (red), seguido pela atualização de `.github/workflows/release.yml` (green).
- **II. Paridade Funcional Antes de Melhoria**: PASS — preserva integralmente os fluxos existentes de `push` de tag e builds Windows/Linux.
- **III. Testes Rigorosos**: PASS — adiciona validação automatizada dos invariantes do workflow de release e mantém o job `test` obrigatório antes de qualquer `build`. Nota: o suporte a macOS no workflow já existe no repositório e é corrigido conforme solicitado explicitamente pela Issue #15 sem alterar a arquitetura desktop.
- **IV–VI. Arquitetura Desktop e Lógica em Rust**: PASS — alteração restrita a CI/CD, sem impacto em código de runtime ou banco SQLite.

## Project Structure

### Documentation (this feature)

```text
specs/053-fix-macos-release-workflow/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── release-workflow-contract.md
└── tasks.md
```

### Source Code (repository root)

```text
.github/workflows/
└── release.yml

frontend/tests/unit/
└── releaseWorkflow.test.js
```

**Structure Decision**: Edição direta do workflow `.github/workflows/release.yml` acompanhada de teste unitário estrutural em `frontend/tests/unit/releaseWorkflow.test.js`.

## Complexity Tracking

Nenhuma violação da Constituição.
