# Quickstart Validation: Curadoria para Extensões (SRC) e Egressos-Dados

## Cenários de Verificação
1. **SRC (`src`)**: editar `Campus` de uma ação com motivo → grava `pending` com `acao_id` e `processo`; envio ao GitHub publica apenas `estado/curadoria.json` via nova branch; segundo envio sem novas edições bloqueia sem duplicar; reconciliar `curadoria_relatorio.json` atualiza `applied`/`conflict`/`invalid`/etc.
2. **Egressos-Dados (`egressos_dados`)**: editar `empresa_atual` de um egresso com motivo → grava `pending` com `slug`; valores proibidos (e-mail, telefone, dinheiro, `<`, `>`, `#A1B2C3`, nome completo do cadastro, >160 chars) são barrados offline; envio publica apenas `data/curadoria.json`; marcar `sent` como `pending_removal` remove da lista no envio seguinte (enviando `[]` se vazia).
3. **Egressos (`egressos`) somente leitura**: UI não exibe controles de envio e backend bloqueia upload para `egressos`.

## Comandos
```bash
cargo test --manifest-path src-tauri/Cargo.toml project_curation
cargo test --manifest-path src-tauri/Cargo.toml sync_github
npm --prefix frontend test
npm --prefix frontend run build && cargo test --manifest-path src-tauri/Cargo.toml
```
