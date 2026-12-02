# Implementation Plan: Bolsistas × Cota × Sexo a partir das Listagens de Matrícula

**Branch**: `043-listagens-cota` | **Date**: 2026-12-02 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/043-listagens-cota/spec.md`

## Summary

Responder "entre os alunos que tiveram bolsa de pesquisa, quantos são cotistas, por sexo?" cruzando, **inteiramente no núcleo Rust e sem rede além do gate de login**, as listagens oficiais de matrícula (`listagem_AAAA_S.xlsx`, lidas com o crate `calamine`) com os bolsistas do pacote canônico do Horizon v2 já importado (`hv2_advisorships.advisorships`, spec 039). A solução adiciona:

1. Migração `009_listagens_cota.sql` com **4 tabelas isoladas e sensíveis** (`lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos`), sem data de nascimento e sem nome bruto; o agrupamento por pessoa (nome normalizado + nascimento) acontece só em memória durante a importação.
2. Módulo de domínio `src-tauri/src/listagens_cota/` (leitura xlsx, normalização, regras de cota/forma/macrocategoria, cruzamento, agregação e **supressão complementar auditada**). O cruzamento bolsista × pessoa **não é persistido**: é recalculado a cada consulta a partir de `hv2_advisorships` e `lc_*`, o que elimina dados derivados obsoletos e reduz o volume de dado sensível armazenado.
3. 5 comandos IPC `listagens_cota_*`, todos iniciando por `state.require_egressos_dados_session()?` (spec 036).
4. Nova página `/egressos-dados/listagens` (componente `ListagensCotaPage.jsx`, envolto por `EgressosDadosWorkspace`), acoplada apenas por `frontend/src/services/api.js`.
5. Exclusão comprovada por teste das tabelas `lc_*` do contexto de IA (042), do ZIP canônico/sincronização GitHub (034/038/039) e dos **snapshots** `.db` (que hoje copiam o banco inteiro e passam a ser higienizados).

## Technical Context

**Language/Version**: Rust 2021 (`rust-version = 1.77.2`, toolchain local 1.100) no núcleo Tauri 2.0; JavaScript/JSX (React 18 + Astro 4.16 + Tailwind 3.4) no front-end.

**Primary Dependencies**: existentes — `tauri 2.11`, `rusqlite 0.32` (`bundled`, `backup`), `serde`/`serde_json`, `zip 2` (já no `Cargo.lock` como 2.4.2), `tauri-plugin-dialog 2`, `tempfile` (dev). **Nova**: `calamine = "=0.26.1"` (leitor xlsx puro Rust, MIT, MSRV 1.73, reutiliza o `zip 2.4.2` já resolvido; ver research R1). Nenhuma dependência nova no front-end.

**Storage**: SQLite `hub.db` no diretório de dados do app; +4 tabelas `lc_*` (44 no total), `exported: false`, declaradas em `registry::LISTAGENS_COTA_ENTITIES`. Exclusões e limpeza com `PRAGMA secure_delete = ON`.

**Testing**: `cargo test` — unitários nos submódulos de `listagens_cota/` (regras, normalização, supressão, cruzamento), integração em `src-tauri/tests/listagens_cota.rs` com planilhas **sintéticas geradas em tempo de teste** (nomes fictícios) e testes de exclusão em `export.rs`, `import.rs`, `ai_chatbot.rs`, `registry.rs`, `db.rs`; verificação opt-in com dados reais em `src-tauri/tests/listagens_cota_dados_reais.rs` (`#[ignore]`, SC-010). `npm test` — Vitest para `api.test.js`, `ListagensCotaPage.test.jsx`, `EgressosDadosWorkspace.test.jsx`.

**Target Platform**: Desktop Linux e Windows (Tauri 2.0).

**Project Type**: `desktop-app` (Tauri 2.0 Rust Core + Astro/React estático).

**Performance Goals**: importar as 6 listagens (~15 mil linhas) em < 2 s (meta SC-002: < 10 s; a leitura crua com `calamine` em release levou ~0,12 s na sondagem); montar a visão (cruzamento + 3 recortes + supressão) em < 200 ms.

**Constraints**: nenhum dado de nascimento persistido (nem hash); nenhuma matrícula, rótulo bruto de cota ou nascimento em respostas agregadas; listas nominais só nos comandos de revisão; dados nunca saem da máquina; limiar de supressão ≥ 5 (pode ser elevado, nunca reduzido); toda regra em Rust.

**Scale/Scope**: 6 arquivos, 15.086 linhas, 4.750 matrículas, ~4,5 mil pessoas; 365 bolsistas; 3 tabelas agregadas × 3 recortes de tipo de bolsa; 5 comandos IPC; 1 página Astro.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Princípio | Status (pré-pesquisa) | Evidência | Pós-design |
|-----------|----------------------|-----------|------------|
| I. TDD Obrigatório | ✅ PASS | As tasks seguirão Red→Green: regras (cotista, forma, macrocategoria), normalização, leitor xlsx, importação, cruzamento, supressão/auditoria, exclusões e componentes React terão testes escritos antes. | ✅ Mantido |
| II. Paridade Funcional Antes de Melhoria | ✅ PASS | Não altera o ciclo importar ZIP → editar → exportar ZIP; teste garante que o ZIP canônico e o upload GitHub são byte a byte iguais com ou sem dados `lc_*`. Não há oráculo Python (spec 024). | ✅ Mantido |
| III. Testes Rigorosos | ✅ PASS | Toda a suíte roda sem arquivos externos (planilhas sintéticas geradas no teste); a verificação com dados reais é adicional e opt-in, nunca a única evidência. Plataformas inalteradas. | ✅ Mantido |
| IV. CRUD Completo | ⚠️ DESVIO JUSTIFICADO | Entidades `lc_*` são somente importação/leitura/limpeza total (declarado na spec, Assumptions). Ver Complexity Tracking. | ⚠️ Mantido (justificado) |
| V. Desktop Local e Autocontido | ⚠️ PASS com ressalva | SQLite local, sem servidor, IPC Tauri, processamento 100% local. Ressalva herdada da spec 036: o gate `egressos-dados` exige rede para abrir a sessão, logo esta funcionalidade fica indisponível offline; o restante do app segue offline. Ver Complexity Tracking. | ⚠️ Mantido (justificado) |
| VI. Lógica de Negócio em Rust | ✅ PASS | Leitura xlsx, normalização, regras, cruzamento, agregação, supressão e montagem dos rótulos exibidos ficam em `src-tauri/src/listagens_cota/`; o front-end só renderiza estruturas prontas via `api.js`. Metadados em `registry.rs`. | ✅ Mantido |

Resultado do gate: **aprovado**, com 2 desvios declarados e justificados abaixo. Nenhum `NEEDS CLARIFICATION` remanescente (todos resolvidos em [research.md](./research.md)).

## Project Structure

### Documentation (this feature)

```text
specs/043-listagens-cota/
├── plan.md              # Este arquivo (/speckit-plan)
├── research.md          # Phase 0: decisões R1–R12
├── data-model.md        # Phase 1: esquema lc_*, estruturas de domínio, regras e estados
├── quickstart.md        # Phase 1: guia de validação (sintético + opt-in real)
├── contracts/
│   ├── ipc-commands.md   # 5 comandos listagens_cota_* e evento de progresso
│   └── frontend-routes.md # rotas apiFetch, página e componentes
└── tasks.md             # Phase 2 (/speckit-tasks — NÃO criado aqui)
```

### Source Code (repository root)

```text
src-tauri/
├── Cargo.toml                         # + calamine = "=0.26.1"
├── migrations/
│   └── 009_listagens_cota.sql         # NOVO: lc_arquivos, lc_pessoas, lc_matriculas, lc_matricula_periodos
├── src/
│   ├── listagens_cota/                # NOVO módulo de domínio (sem dependência do Tauri)
│   │   ├── mod.rs                     # API pública: importar, status, visao, revisao, limpar; constantes
│   │   ├── normalizacao.rs            # dobra de acentos, nome normalizado, rótulo normalizado, sexo
│   │   ├── xlsx.rs                    # leitura calamine: título, cabeçalho por varredura, linhas brutas
│   │   ├── importacao.rs              # nome do arquivo→período, consolidação por matrícula, agrupamento por pessoa, transação
│   │   ├── regras.rs                  # cotista/não cotista/não informado, classe da forma, macrocategoria, divergência, rótulo canônico da forma
│   │   ├── bolsistas.rs               # extração única de bolsistas (hv2_advisorships ou JSON de iniciativas) → Bolsista/Bolsa, tipo
│   │   ├── cruzamento.rs              # situação do vínculo, matrícula contemporânea, "possível variação de nome"
│   │   ├── agregacao.rs               # tabelas por recorte (todas/remunerada/voluntária) e montagem das views
│   │   ├── supressao.rs               # supressão primária + complementar conjunta e auditoria (posto + limites)
│   │   └── fixtures.rs                # gerador de listagens .xlsx sintéticas (pub, #[doc(hidden)]) para testes
│   ├── registry.rs                    # + LISTAGENS_COTA_ENTITIES (exported: false) e listagens_cota_tables()
│   ├── db.rs                          # + migração 009; teste de contagem 40 → 44 tabelas
│   ├── import.rs                      # snapshot_with_prefix passa a higienizar lc_* na cópia (secure_delete + VACUUM)
│   ├── commands.rs                    # + 5 comandos listagens_cota_* (gate na 1ª linha)
│   ├── lib.rs                         # + `pub mod listagens_cota`, registro dos comandos, rota /egressos-dados/listagens
│   ├── export.rs / ai_chatbot.rs      # apenas novos testes de exclusão (sem mudança de comportamento)
└── tests/
    ├── listagens_cota.rs              # NOVO: integração ponta a ponta com xlsx sintéticos + exclusões
    └── listagens_cota_dados_reais.rs  # NOVO: SC-010, #[ignore]; RH_LISTAGENS_DIR + RH_ADVISORSHIPS_JSON (padrão exports/advisorships_canonical.json) ou RH_HORIZON_V2_PACKAGE

frontend/
├── src/
│   ├── services/api.js                # + rotas /listagens-cota/* e onListagensCotaImportProgress
│   ├── components/
│   │   ├── ListagensCotaPage.jsx      # NOVO: importação, visão (tabelas + barras), cobertura, divergência, revisão
│   │   └── EgressosDadosWorkspace.jsx # + mode="listagens"
│   ├── layouts/EgressosDadosDashboard.astro # + item de menu "Bolsistas × Cota"
│   └── pages/egressos-dados/listagens.astro # NOVO
└── tests/unit/
    ├── api.test.js                    # + roteamento /listagens-cota/*
    ├── ListagensCotaPage.test.jsx     # NOVO
    └── EgressosDadosWorkspace.test.jsx # + modo listagens
```

**Structure Decision**: Mantém a arquitetura Tauri + Astro/React. Por ser o maior conjunto de regras novas desde `egressos_dados_domain.rs` (2,9 mil linhas num arquivo), o domínio vai em um **diretório de módulo** com submódulos pequenos e testáveis isoladamente; `commands.rs` permanece fino (gate → conexão → chamada de domínio). O front-end ganha uma página dentro da área já protegida de `egressos-dados`, reaproveitando o gate visual `EgressosDadosWorkspace`.

## Fluxos principais

1. **Importação** (`listagens_cota_import`): gate → (diálogo de pasta/arquivos *após* o gate) → filtrar `listagem_AAAA_S.xlsx` → por arquivo: ler com `calamine`, localizar título e cabeçalho, validar período título×nome → linhas brutas (nascimento só em memória) → consolidar por matrícula (período mais recente prevalece) → agrupar por (nome normalizado, nascimento) → descartar nascimentos → atribuir chaves estáveis de pessoa → **uma transação** `DELETE lc_*` + `INSERT` (com `secure_delete`) → resumo. Qualquer erro antes do `COMMIT` preserva a base anterior.
2. **Visão** (`listagens_cota_get_view`): gate → carregar bolsistas de `hv2_advisorships` e índice de pessoas `lc_*` → cruzar → classificar cada vinculado (matrícula contemporânea → classe de cota, macrocategoria, forma, sexo, divergência) → agregar os **3 recortes** → supressão conjunta + auditoria → devolver o recorte pedido, já com rótulos e marcadores prontos para exibição.
3. **Revisão** (`listagens_cota_list_review`): gate → mesmo cruzamento → lista de ambíguos / bolsa anterior / sem correspondência com nome do bolsista (Horizon), bolsas, nº e cursos dos candidatos, sinal "possível variação de nome" — sem matrícula, nascimento ou cota.
4. **Limpeza** (`listagens_cota_clear`): gate → transação `DELETE` nas 4 tabelas com `secure_delete` → `VACUUM`.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| **Princípio IV — sem CRUD individual** para `lc_arquivos`, `lc_pessoas`, `lc_matriculas`, `lc_matricula_periodos` (apenas importar, ler agregados/revisão e limpar tudo) | As entidades são cópia derivada de documentos oficiais (listagens do registro acadêmico) com dados pessoais sensíveis (LGPD: raça via cota, renda, deficiência). Editar uma linha à mão criaria divergência silenciosa com a fonte oficial, quebraria a idempotência da reimportação (FR-006/SC-003) e ampliaria a superfície de exposição (telas de edição exibiriam matrícula e cota bruta, vedadas pela FR-018 e SC-006). A correção correta é na origem, seguida de reimportação. | **CRUD completo**: rejeitado pelos motivos acima e por estar fora do escopo declarado na spec ("CRUD manual dos registros importados"). **Edição apenas de "situação"/"cota"**: rejeitada porque é justamente o dado sensível e transformaria o app em fonte de verdade concorrente da secretaria acadêmica. |
| **Princípio V — indisponível offline** (ressalva herdada da spec 036) | A spec exige o mesmo gate de `egressos-dados` (membro ativo de `ifesserra-lab`, verificado no GitHub e mantido só em memória). Os dados são sensíveis e o gate é o único controle de acesso existente além do login local. | **Gate só com login local**: rejeitado porque qualquer conta local veria dados sensíveis (o login local não identifica membros da organização). **Cache offline da autorização**: rejeitado porque a spec 036 define a sessão como exclusivamente em memória e criar persistência de credencial é decisão de outra feature. O restante do aplicativo continua 100% offline. |
| **Nova dependência `calamine`** (não é violação, registrada por transparência) | `.xlsx` é ZIP + XML (shared strings, inline strings, células mescladas, estilos); o parser precisa ser robusto às variações reais. | Parser próprio sobre `zip` + XML: mais código para manter e testar, sem ganho; ver research R1. |
