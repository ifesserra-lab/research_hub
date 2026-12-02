# Frontend Routes & API Coupling Contract: Bolsistas × Cota × Sexo

**Feature**: `043-listagens-cota`  
**Date**: 2026-12-02  

## 1. Rotas em `frontend/src/services/api.js`

Única fronteira JS→Rust (Princípio VI). O front-end não contém regra de cota, normalização, cruzamento nem supressão: apenas repassa argumentos e renderiza `CotaSexoView` como recebida.

| Método e Rota (`apiFetch`) | Comando Tauri (`invoke`) | Argumentos repassados |
|----------------------------|--------------------------|-----------------------|
| `GET /listagens-cota/status` | `listagens_cota_status` | — |
| `POST /listagens-cota/import` | `listagens_cota_import` | `{ paths: b?.paths ?? null, selecao: b?.selecao ?? null }` |
| `GET /listagens-cota/view?filtro=…&limiar=…` | `listagens_cota_get_view` | `{ filtro: q.get('filtro') ?? null, limiar: q.has('limiar') ? Number(q.get('limiar')) : null }` |
| `GET /listagens-cota/review?filtro=…&situacao=…` | `listagens_cota_list_review` | `{ filtro, situacao }` (nulos quando ausentes) |
| `DELETE /listagens-cota/data` | `listagens_cota_clear` | — |

Listener exportado (mesmo padrão de `onEgressosDadosImportProgress`):

```js
export function onListagensCotaImportProgress(callback) // listen('listagens-cota-import://progress', …)
```

Erros chegam como `Error(message)` (contrato de `AppError`); `kind: "org_unauthorized"` faz o componente voltar ao gate de login.

## 2. Página, layout e componentes

1. **Página** `frontend/src/pages/egressos-dados/listagens.astro` → `<EgressosDadosDashboard>` + `<EgressosDadosWorkspace mode="listagens" client:load />`. Rota `/egressos-dados/listagens` adicionada a `ROUTES` em `src-tauri/src/lib.rs` (teste de resolução de rotas existente).
2. **Menu lateral** `EgressosDadosDashboard.astro`: novo item "Bolsistas × Cota" → `/egressos-dados/listagens`, ao lado de Tabelas, Assistente IA e Controle de Dados. A página **não** inclui o painel de Assistente IA.
3. **Gate** `EgressosDadosWorkspace.jsx`: novo `mode="listagens"` renderiza `ListagensCotaPage` somente com `authorized: true`; sem sessão mostra o mesmo formulário de token da organização.
4. **`ListagensCotaPage.jsx`** (componente novo, apresentação pura):
   - **Importação**: botões "Escolher pasta" e "Escolher arquivos" (`POST /listagens-cota/import` com `selecao`), atalho para `pasta_sugerida` quando `pasta_sugerida_existe`; barra de progresso via `onListagensCotaImportProgress`; resumo (arquivos lidos/rejeitados/ignorados/com aviso, linhas por motivo, matrículas, pessoas, períodos, formas não catalogadas).
   - **Filtro** "Tipo de bolsa": Todas (padrão) / Remunerada / Voluntária → novo `GET /listagens-cota/view?filtro=`.
   - **Cobertura**: cartões vinculados, ambíguos, bolsa anterior aos períodos importados, sem correspondência, % vinculado; aviso de orientações sem identificação.
   - **Resposta principal**: tabela T1 e barras empilhadas F/M/não informado por classe, desenhadas com Tailwind a partir de `Celula.valor`; células suprimidas exibem `Celula.exibicao` ("< 5" ou "x") sem barra; legenda vinda do núcleo.
   - **Detalhe dos cotistas** (T2) e **Forma de ingresso** (T3) com o mesmo renderizador de tabela; indicador **Divergência Cota × Forma**.
   - **Estados vazios** conforme `estado`: `sem_listagens` (orienta importar), `sem_bolsistas` (orienta importar o pacote Horizon v2), `dados_insuficientes` (mensagem sem números).
   - **Revisão** (aba/seção recolhível): `GET /listagens-cota/review` com filtro de situação; tabela nome do bolsista, situação, bolsas, nº/cursos de candidatos, selo "possível variação de nome".
   - **Limpar dados importados**: confirmação explícita → `DELETE /listagens-cota/data` → recarrega status.

## 3. Testes Vitest (`frontend/tests/unit/`)

| Arquivo | Verifica |
|---------|----------|
| `api.test.js` | cada rota da tabela §1 chama o comando certo com os argumentos certos (inclusive nulos) |
| `ListagensCotaPage.test.jsx` | estado vazio; renderiza T1/T2/T3 a partir de um `CotaSexoView` de exemplo; célula suprimida mostra "< 5"/"x" e não desenha barra; troca de filtro refaz a chamada; soma da cobertura exibida; confirmação antes de limpar; revisão lista sem campo de matrícula |
| `EgressosDadosWorkspace.test.jsx` | `mode="listagens"` não renderiza a página sem autorização e renderiza com autorização |
