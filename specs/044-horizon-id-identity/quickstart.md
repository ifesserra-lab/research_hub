# Quickstart: Validação da Identidade por `horizon_id` (Issue #4 — 1/5)

**Feature**: `044-horizon-id-identity`  
**Date**: 2026-12-09  
**Contracts**: [horizon-id-identity.md](./contracts/horizon-id-identity.md) | **Data Model**: [data-model.md](./data-model.md)

## Pré-requisitos

- Toolchain Rust (`cargo test` em `src-tauri/`).
- Node.js / npm (`npm test` em `frontend/`).

## 1. Validação do Núcleo Rust (`cargo test`)

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Cenários cobertos:
- **Migração `010_horizon_v2_horizon_id.sql` (`db.rs`)**:
  - Banco novo e banco migrado a partir da versão 9 passam a ter a coluna `horizon_id` e índice `idx_hv2_*_horizon_id` em todas as 15 tabelas `hv2_*`, sem alterar tabelas legadas.
- **Registro de entidades (`registry.rs`)**:
  - Todas as 15 entidades de `HORIZON_V2_ENTITIES` declaram `horizon_id` e possuem mapeamento explícito para `entity_type` (incluindo `researchers` e `students` → `person`).
- **Importação (`import.rs`)**:
  - Importar `exports_canonical.zip` com `horizon_ids_canonical.json` preenche `horizon_id` nas 15 tabelas pelo par `(entity_type, id)`.
  - Reimportar um segundo ZIP onde o mesmo pesquisador muda de `id` numérico (ex.: `10` → `99`) preserva exatamente o mesmo `horizon_id`.
  - Linhas sem correspondência em `horizon_ids_canonical.json` aparecem em `horizon_id_report` com totais exatos por tabela e amostra limitada a 100 itens (`omitted` correto).
  - ZIP sem `horizon_ids_canonical.json` prossegue a importação com `catalog_present = false` e lista todas as linhas importadas no relatório.
  - `horizon_ids_canonical.json` malformado falha com erro claro antes de alterar o banco.
- **CRUD, busca e imutabilidade (`crud.rs`)**:
  - `hv2_list` busca por `horizon_id` exato e parcial (inclusive com `:`, `/` e `-`), mantendo busca por `id` numérico e texto.
  - `hv2_get_by_horizon_id` e `hv2_resolve_by_horizon_id` localizam registros pela identidade estável.
  - `hv2_update` ignora tentativas de sobrescrever `horizon_id`.
- **Exportação canônica (`export.rs`)**:
  - `build_horizon_v2_archive` não vaza a coluna `horizon_id` para arquivos `*_canonical.json` originais que não a continham.

## 2. Validação do Front-end (`Vitest`)

```bash
npm --prefix frontend test
```

Cenários cobertos:
- `EntityForm`: exibe `horizon_id` somente leitura com botão de copiar na aba Horizon v2, e exibe aviso claro `"Sem horizon_id associado"` quando ausente; não altera formulários de outros escopos.
- `DataControlCenter` / `SyncPanel`: exibe o resumo de `horizon_id_report` (aviso de catálogo ausente, totais por entidade, amostra até 100 itens e contagem de omitidos).

## 3. Validação Manual End-to-End (Opcional)

1. Abrir o ResearchHub na aba **Horizon**.
2. Importar um `exports_canonical.zip` recente do `horizon_etl` (localmente ou via GitHub).
3. Conferir o resumo pós-importação (0 sem `horizon_id` ou relatório detalhado caso haja ausências).
4. Em **Pesquisadores**, buscar pelo `horizon_id` (ex.: `person:lattes:...`) na barra de busca.
5. Abrir o detalhe do pesquisador e conferir a exibição do `horizon_id` com botão de copiar.
