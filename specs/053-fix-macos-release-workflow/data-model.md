# Data Model: Workflow de Release (`.github/workflows/release.yml`)

**Feature**: `053-fix-macos-release-workflow`  
**Date**: 2026-12-10

## `on.workflow_dispatch.inputs`

| Input | Type | Required | Default | Description |
|-------|------|----------|---------|-------------|
| `tag` | `string` | `false` | `""` | Tag alvo opcional (ex.: `v1.6.0`) para fazer checkout e anexar instaladores à release existente |
| `platform` | `choice` | `false` | `all` | Plataforma(s) a compilar: `all`, `macos`, `windows`, `linux` |

## Matriz `jobs.build.strategy.matrix.include`

| `key` | `platform` | `target` | `rust-targets` | `bundles` |
|-------|------------|----------|----------------|-----------|
| `macos` | `macos-14` | `universal-apple-darwin` | `aarch64-apple-darwin,x86_64-apple-darwin` | `app,dmg` |
| `windows` | `windows-latest` | `""` | `""` | `msi,nsis` |
| `linux` | `ubuntu-latest` | `""` | `""` | `deb,rpm,appimage` |
