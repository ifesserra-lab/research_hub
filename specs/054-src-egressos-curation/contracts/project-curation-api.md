# Contracts: Curadoria SRC e Egressos-Dados (`api.js` ↔ `commands.rs`)

## 1. Edição com curadoria
- `PUT /src/acoes/:id` (`src_update_acao`): recebe `_curation_reason` opcional; exige motivo apenas se algum dos 6 campos aceitos (`Campus`, `Coordenador(a)`, `Natureza`, `Tipo ação`, `Grande área conhecimento`, `Área temática principal`) mudar; grava/consolida operação `pending` em `project_curation_operations`.
- `PUT /egressos-dados/rows/:id` (`egressos_dados_update_row`): recebe `_curation_reason` opcional; exige motivo apenas se algum dos 3 campos aceitos (`cargo_atual`, `empresa_atual`, `local_atual`) mudar em registro com `slug` válido; grava/consolida operação `pending` em `project_curation_operations`.

## 2. Gestão da fila (`/curation/...`)
- `GET /curation/operations?project=src|egressos_dados[&status=...]`: retorna `{ items, counts }`.
- `DELETE /curation/operations/:opId?project=src|egressos_dados`: desfaz `pending` (restaura valor anterior local) ou descarta `invalid`.
- `POST /curation/operations/:opId/mark-removal?project=egressos_dados`: marca operação `sent`/`applied`/`conflict` como `pending_removal`.
- `POST /curation/operations/refresh-report?project=src|egressos_dados`: consulta o relatório remoto (`curadoria_relatorio.json`), reconcilia por `op_id`, reaplica abertas e retorna resumo de reconciliação.

## 3. Envio e Bloqueio no GitHub (`POST /github/upload`)
- `project = "src"`: envia **exclusivamente** `estado/curadoria.json` (fallback automático quando `path` configurado ainda for `.json` legado de dados inteiros ou `estado/curadoria.json`), retornando `sent_operations` e eventuais `skipped_operations`.
- `project = "egressos_dados"`: envia **exclusivamente** `data/curadoria.json` (incluindo exclusão de `pending_removal`; lista vazia = `[]`), retornando `sent_operations` e `skipped_operations`.
- `project = "egressos"`: retorna erro de validação/configuração em `check_upload_allowed("egressos")`, e UI (`egressos/index.astro` + `SyncPanel.jsx`) mantém modo somente leitura.
