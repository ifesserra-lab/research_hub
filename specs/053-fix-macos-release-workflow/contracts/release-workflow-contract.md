# Contract: `.github/workflows/release.yml` (Issue #15)

## 1. Disparo por `push` de tag (`v*.*.*`)
- Executa `test` (checkout na tag, `timeout-minutes: 30`).
- Executa `build` (`needs: test`, `timeout-minutes: 90`, `fail-fast: false`) para todas as 3 entradas (`macos`, `windows`, `linux`).
- `tauri-action@v0` cria/atualiza a release com `tagName = github.ref_name` e `releaseName = ResearchHub <tag>`.

## 2. Disparo manual (`workflow_dispatch`) com `tag` preenchida (ex.: `tag = v1.6.0`, `platform = macos`)
- `test` faz checkout em `refs/tags/v1.6.0` e roda os testes obrigatórios.
- `build` executa apenas a entrada cuja `matrix.key == inputs.platform` (ou todas se `platform == all`), fazendo checkout em `refs/tags/v1.6.0`.
- `tauri-action@v0` resolve `tagName = inputs.tag` e `releaseName = ResearchHub <inputs.tag>`, anexando os novos bundles (`.dmg`/`.app`) à release `v1.6.0` sem remover assets existentes de Windows/Linux.

## 3. Disparo manual (`workflow_dispatch`) sem `tag` (`tag = ""`)
- `test` e `build` rodam sobre o ref selecionado no botão *Run workflow*.
- `tauri-action@v0` recebe `tagName = ""` (não cria/altera releases) e o step `actions/upload-artifact@v4` envia os instaladores como artifacts de execução.
