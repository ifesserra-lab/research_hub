# Contract: Envio de `data/curation/horizon_curations.json` para o GitHub

**Feature**: `047-curation-github-upload` (Issue #7 — Curadoria como fonte de verdade 4/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Configuração de Destino (`horizon_v2`)

- Caminho padrão efetivo: `data/curation/horizon_curations.json` (assumido automaticamente se o caminho salvo estiver vazio ou terminar em `.zip`).
- Validação em `set_project_config("horizon_v2", ...)`: exige extensão `.json` (como `src`).
- Download (`sync_download` com `project = "horizon_v2"`): continua aceitando arquivos `.zip` (`exports_canonical.zip`) sem alteração.

## 2. Comando IPC `sync_upload` (`POST /github/upload` com `project = "horizon_v2"`)

### Entrada (inalterada — SEP-038)

```json
{
  "project": "horizon_v2",
  "confirmOverwrite": false,
  "createNewBranch": true,
  "baseBranch": "main",
  "newBranch": "update/horizon_v2-20261209-152500",
  "targetBranch": null
}
```

### Fluxo de Execução

1. Carrega todas as operações de `hv2_curation_operations` e verifica se há ao menos uma operação `pending`.
2. Valida todas as operações locais contra a allowlist da spec 046 e a barreira LGPD (qualquer erro retorna `AppError::Validation` sem chamadas de rede).
3. Consulta `GET /repos/{owner}/{repo}/contents/{cfg.path}?ref={base_branch}`:
   - Se `200 OK`: mescla as operações remotas com as locais sem duplicatas por `op_id`.
   - Se `404 Not Found`: usa apenas as operações locais.
4. Serializa `{"format_version": 1, "operations": [...]}` em ordem `(created_at ASC, op_id ASC)` com `author` sanitizado.
5. Publica via Git Data API em nova branch (ou branch selecionada com checagem de conflito).
6. Somente após sucesso do commit, atualiza as operações `pending` incluídas para `status = 'sent'`.

### Saída (`UploadResult`)

```json
{
  "commit_sha": "abc1234...",
  "html_url": "https://github.com/ifesserra-lab/horizon_etl/commit/abc1234...",
  "replaced": false,
  "branch": "update/horizon_v2-20261209-152500",
  "created_branch": true,
  "sent_operations": 3
}
```

- `sent_operations: Option<usize>` (omitido quando `None` para retrocompatibilidade com os demais projetos).

## 3. Contrato de Interface

- **`SyncPanel.jsx` (quando `project === 'horizon_v2'`):**
  - Placeholder de caminho de destino: `data/curation/horizon_curations.json`.
  - Aviso de envio explica que o Horizon envia `data/curation/horizon_curations.json` em nova branch para revisão via Pull Request.
  - Mensagem de sucesso exibe a quantidade de operações enviadas quando `res.sent_operations` estiver presente.
- **`CurationOperationsPage.jsx`:**
  - Quando `counts.pending > 0`, exibe botão/link rápido `"Enviar correções ao GitHub"` apontando para `/horizon`.
