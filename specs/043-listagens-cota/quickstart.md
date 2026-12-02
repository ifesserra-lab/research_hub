# Quickstart & Validation Guide: Bolsistas × Cota × Sexo (`043-listagens-cota`)

Referências: [contracts/ipc-commands.md](./contracts/ipc-commands.md) · [contracts/frontend-routes.md](./contracts/frontend-routes.md) · [data-model.md](./data-model.md) · [research.md](./research.md)

## Pré-requisitos

- Rust stable (`cargo`) e Node.js 20+ (`npm`); dependência nova `calamine 0.26.1` baixada uma vez com `cd src-tauri && cargo fetch` (depois o build funciona com `--offline`).
- Para a validação manual e a verificação opt-in: as listagens reais em `dados-locais/listagens/` (fora do Git) e a fonte de bolsistas `exports/advisorships_canonical.json` (export canônico legado deste repositório, base dos números da SC-010).
- **Nunca** copie planilhas, nomes ou matrículas para issues, commits, logs ou mensagens de teste.

## 1. Suíte automatizada (CI e local, sem dados reais)

```bash
cd src-tauri && cargo test          # unitários de listagens_cota/*, integração tests/listagens_cota.rs, exclusões
cd frontend && npm test             # api.test.js, ListagensCotaPage.test.jsx, EgressosDadosWorkspace.test.jsx
cd frontend && npm run build        # inclui /egressos-dados/listagens
```

Resultados esperados:

| Cenário | Prova |
|---------|-------|
| Importação de 2 planilhas sintéticas (título na linha 1, linha 2 vazia, cabeçalho na 3) | resumo com arquivos, linhas, matrículas, pessoas; nenhuma coluna de nascimento no schema (US1-1/3) |
| Matrícula em 3 períodos | 1 linha em `lc_matriculas`, 3 em `lc_matricula_periodos`, valores do período mais recente (US1-2) |
| Homônimos com nascimentos diferentes / mesma pessoa com 2 matrículas | 2 pessoas / 1 pessoa (US1-3/4) |
| Reimportar 2× | contagens e chaves `P…` idênticas (SC-003) |
| Título ausente / período divergente / cabeçalho faltando / nome fora do padrão | aviso / rejeitado / rejeitado / ignorado (US1-6/7) |
| Cruzamento com casos vinculado, sem correspondência, anterior, ambíguo, 2 matrículas, acentos/caixa/pontuação | 100% classificados; matrícula contemporânea; 0 homônimos vinculados (SC-004) |
| Regras de cota e forma | tabelas de teste com os 44 rótulos de forma e 23 de cota reais (só rótulos) — SC-009 |
| Supressão | casos dirigidos + força bruta: nenhuma célula suprimida tem valor único (SC-006) |
| Gate | os 5 comandos sem sessão → `org_unauthorized` (SC-007) |
| Exclusões | sentinelas `lc_*` ausentes de ZIPs, upload, contexto de IA e snapshots (SC-008) |

## 2. Verificação opt-in com dados reais (SC-010, somente local)

```bash
cd src-tauri
# Fonte padrão (linha de base da SC-010):
RH_LISTAGENS_DIR=../dados-locais/listagens \
RH_ADVISORSHIPS_JSON=../exports/advisorships_canonical.json \
cargo test --test listagens_cota_dados_reais -- --ignored --nocapture

# Alternativa: outro pacote Horizon v2 (só invariantes; números diferentes são esperados)
RH_LISTAGENS_DIR=../dados-locais/listagens \
RH_HORIZON_V2_PACKAGE=/caminho/para/pacote_canonico.zip \
cargo test --test listagens_cota_dados_reais -- --ignored --nocapture
```

Defina **uma** das duas fontes (`RH_ADVISORSHIPS_JSON` ou `RH_HORIZON_V2_PACKAGE`); com as duas, o teste falha.

Esperado **com `exports/advisorships_canonical.json`** (483 orientações com bolsa, 365 pessoas; apenas agregados, antes da supressão): 365 bolsistas; 268 vinculados, 0 ambíguos, 90 bolsa anterior, 7 sem correspondência; cotistas 99 (46 F, 53 M), não cotistas 158 (42 F, 116 M), não informados 11 (3 F, 8 M); PPI 57, EP + renda 19, EP 17, PcD 6, Outras 0. Esses números são uma linha de base de regressão para essa entrada específica, não uma verdade universal: com outro pacote os números mudam e o teste verifica só os invariantes (soma da cobertura, cotistas = soma das macrocategorias). Sem os dados, o teste falha com mensagem orientando a definir as variáveis. `cargo test` sem `--ignored` (CI) nunca o executa.

## 3. Validação manual no aplicativo (`make run`)

1. Faça login, abra **Egressos — Dados** e autentique-se com token de membro de `ifesserra-lab`.
2. Menu **Bolsistas × Cota** → estado vazio orienta importar.
3. **Escolher pasta** → `dados-locais/listagens/` → conferir o resumo (6 arquivos, 15.086 linhas, 4.750 matrículas).
4. Conferir a visão: cobertura soma o total; T1/T2/T3 com "< 5"/"x" onde aplicável; alternar **Remunerada/Voluntária** e confirmar que nenhuma célula suprimida em um filtro aparece deduzível pelos outros.
5. Abrir **Revisão**: nomes de bolsistas, sem matrícula/nascimento/cota.
6. Encerrar a sessão `egressos-dados` → a página volta ao gate.
7. **Limpar dados importados** → estado vazio; `ls <app-data>/snapshots` e confirmar (opcional, com `sqlite3`) que `lc_*` estão vazias em snapshots novos.
8. `git status --ignored dados-locais` → planilhas aparecem apenas como ignoradas.

## 4. Divergências registradas na execução (T090/T092)

- **SC-010 com dados reais (resolvido)**: a primeira execução deu 99 cotistas contra 100 da linha de base. A diferença (3 pessoas) vinha do cálculo ad hoc usado no clarify, que escolhia, entre as matrículas sobrepostas à bolsa, a de período mais recente **em geral** (com desempate pela ordem de um `set`), em vez do **maior período sobreposto** com desempate fixo definido em R8. Reaplicando a regra R8 nesse cálculo independente, ele reproduz exatamente o resultado da implementação; a linha de base foi corrigida para 99 (46 F, 53 M) / 157 (42 F, 115 M) / PPI 57.
- A validação manual com `make run` (§3) não foi executada nesta rodada (sem interface gráfica); `cargo test`, `npm test` e `npm run build` (gera `/egressos-dados/listagens`) passaram.
