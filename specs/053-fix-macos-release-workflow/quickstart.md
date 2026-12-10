# Quickstart Validation: Workflow de Release macOS

## Validação Local Automatizada

```bash
npm --prefix frontend test -- tests/unit/releaseWorkflow.test.js
npm --prefix frontend test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Recuperação do Instalador macOS da Release `v1.6.0` (após merge)

1. No GitHub → **Actions** → **Release** → **Run workflow**.
2. Preencher:
   - `tag`: `v1.6.0`
   - `platform`: `macos`
3. Confirmar que apenas `test` + `build (macos-14, universal-apple-darwin)` executam e que o `.dmg`/`.app` universal é anexado à release `v1.6.0`.
