# Contract: Identidade `horizon_id`, Busca, Detalhe e Relatório de Importação

**Feature**: `044-horizon-id-identity` (Issue #4 — Curadoria como fonte de verdade 1/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## 1. Contrato de Importação (`import_horizon_v2_zip` e `sync_download` para `horizon_v2`)

Ambos os fluxos retornam `ImportSummary` (JSON via IPC Tauri / `frontend/src/services/api.js`) com o novo campo opcional `horizon_id_report`:

```json
{
  "tables": [
    { "table": "researchers", "rows": 120 },
    { "table": "campuses", "rows": 22 }
  ],
  "total_rows": 142,
  "snapshot": "/.../snapshots/horizon-v2-1765290000.db",
  "horizon_id_report": {
    "catalog_present": true,
    "total_missing": 2,
    "by_table": [
      { "table": "researchers", "entity_type": "person", "missing": 1 },
      { "table": "campuses", "entity_type": "campus", "missing": 1 }
    ],
    "sample": [
      { "table": "researchers", "entity_type": "person", "id": 999, "label": "Fulano de Tal" },
      { "table": "campuses", "entity_type": "campus", "id": 88, "label": "Campus Exemplo" }
    ],
    "omitted": 0
  }
}
```

- Quando `catalog_present == true` e `total_missing == 0`, `by_table` e `sample` são listas vazias e `omitted == 0`.
- Quando `total_missing > 100`, `sample` contém exatamente os primeiros 100 itens encontrados e `omitted == total_missing - 100`.
- No Horizon legado (`import_zip` / `sync_download` com `project = "horizon"`), `horizon_id_report` é omitido (`None`).

## 2. Contrato de Leitura, Busca e Consulta por `horizon_id`

### Listagem e Busca (`GET /horizon-v2/:route?search=...` → `hv2_list`)

- Cada item retornado em `items` inclui a chave `"horizon_id": "<string>" | null`.
- Quando `search` é informado (não vazio após `trim`), o backend retorna registros onde:
  - `id = <numérico>` (se o termo for inteiro positivo ASCII), OU
  - `<search_column> LIKE '%<escaped>%' ESCAPE '\'` (se a entidade possuir `search_column`), OU
  - `horizon_id LIKE '%<escaped>%' ESCAPE '\'`.

### Detalhe (`GET /horizon-v2/:route/:id` → `hv2_get`)

- Retorna o objeto do registro contendo `"horizon_id": "<string>" | null`.
- `PUT /horizon-v2/:route/:id` (`hv2_update`) ignora qualquer campo `"horizon_id"` enviado no corpo, preservando o valor gravado na importação.

### Consulta Direta por `horizon_id` (`GET /horizon-v2/:route/by-horizon-id?horizon_id=...` → `hv2_get_by_horizon_id`)

- Entrada: `route: String` (uma das 15 rotas Horizon v2) e `horizon_id: String` (exato).
- Saída: `Record` (objeto JSON completo do registro) ou erro `NotFound` caso não exista naquela entidade.

## 3. Contrato de Interface (Front-end)

### Tela de Detalhe (`EntityForm.jsx` / `EntityPage.jsx`)
- Na aba Horizon v2 (`apiPrefix === '/horizon-v2'`), ao abrir um registro existente para visualização/edição:
  - Exibe bloco somente leitura **Horizon ID** com o valor completo em fonte monoespaçada e botão **Copiar** (feedback visual rápido de copiado).
  - Quando `horizon_id` for `null`/vazio, exibe indicação clara `"Sem horizon_id associado"`.
- Nas tabelas de listagem (`EntityTable.jsx`), **nenhuma nova coluna** de `horizon_id` é adicionada (conforme Clarificação Q2); a barra de busca já aceita `horizon_id` diretamente.

### Resumo Pós-Importação (`DataControlCenter.jsx` e `SyncPanel.jsx`)
- Quando `horizon_id_report` estiver presente:
  - Se `catalog_present === false`: exibe aviso explícito informando que `horizon_ids_canonical.json` não foi encontrado no pacote importado.
  - Se `total_missing > 0`: exibe alerta com `total_missing`, contagem exata por entidade (`by_table`), lista detalhada da amostra (`sample`, até 100 itens com entidade, `#id` e rótulo) e aviso `"+ <omitted> registros adicionais omitidos"` quando `omitted > 0`.
  - Se `catalog_present === true && total_missing === 0`: exibe confirmação discreta de que 100% dos registros foram associados ao seu `horizon_id`.
