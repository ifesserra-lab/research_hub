# Quickstart Validation: Curadoria Não Bloqueante

## Cenários de Verificação

1. **Edição local sem operação na fila (`FR-001`, `FR-002`)**:
   - Editar `person.resume` sem informar `reason` → atualiza `hv2_researchers` e não cria registro em `hv2_curation_operations`.
   - Editar simultaneamente `person.campus` e `person.resume` com `reason` → atualiza ambos em `hv2_researchers` e cria apenas 1 operação `pending` (`person.campus`).
2. **Envio parcial não bloqueante (`FR-003`, `FR-004`, `FR-005`, `FR-007`)**:
   - Ter na tabela `hv2_curation_operations`: 2 `pending` válidas, 1 `pending` inválida (campo não aceito ou PII/LGPD) e 1 histórica `invalid`.
   - Executar envio ao GitHub → JSON publicado contém as 2 válidas, apenas essas 2 viram `sent`, a `pending` inválida continua `pending` e aparece em `UploadResult.skipped_operations` (e no aviso do `SyncPanel`).
   - Quando restar apenas 1 `pending` inválida e 0 válidas → envio falha localmente com `AppError::Validation` sem chamadas HTTP.
3. **Descarte de operação `invalid` (`FR-006`)**:
   - Na tela `/horizon/curadoria`, clicar em **Descartar** em uma linha com `status === "invalid"` → `DELETE /horizon-v2/curation/operations/:opId` remove a linha sem erro e sem alterar `hv2_*`.

## Comandos de Teste

```bash
cargo test --manifest-path src-tauri/Cargo.toml curation_domain
cargo test --manifest-path src-tauri/Cargo.toml sync_github
npm --prefix frontend test
npm --prefix frontend run build && cargo test --manifest-path src-tauri/Cargo.toml
```
