# Research: Registro de Correções como Operações de Curadoria (`set_field`)

**Feature**: `045-curation-operations-log` (Issue #5 — Curadoria como fonte de verdade 2/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## R1. Tabela dedicada e isolamento contra reimportações de ZIP

- **Decision**: Criar a migração `src-tauri/migrations/011_horizon_curation_operations.sql` (`PRAGMA user_version = 11`) com a tabela `hv2_curation_operations`, fora do catálogo `HORIZON_V2_ENTITIES`, e gerar `op_id` (UUID v4 RFC 4122) e `created_at` (UTC ISO 8601 `YYYY-MM-DDTHH:MM:SSZ`) diretamente via SQLite (`randomblob` / `strftime`) + Rust puro, sem adicionar crates externas em `Cargo.toml`.
- **Rationale**:
  - `import_horizon_v2_archive` limpa apenas as 15 tabelas de `HORIZON_V2_ENTITIES`, portanto `hv2_curation_operations` sobrevive integralmente a reimportações de `exports_canonical.zip` (FR-001, SC-005).
  - O schema já contempla colunas opcionais (`merged_horizon_ids_json`, `report_outcome`, `report_reason`, `report_source_value`) e valores de `status` (`already_matched`, `invalid`, `missing_record`, `superseded`) que serão usados pelas Issues #6, #7 e #8, evitando migrações destrutivas no futuro.
  - Usar `randomblob` do SQLite (embasado no CSPRNG do sistema operacional) + `strftime('%Y-%m-%dT%H:%M:%SZ', 'now')` evita adicionar novas dependências (`uuid`, `chrono`) e funciona identicamente em Linux e Windows.
- **Alternatives considered**:
  - Adicionar `uuid` e `chrono` ao `Cargo.toml`: desnecessário para uma única função de geração UUID v4 e timestamp UTC, e aumentaria tempo de compilação.

## R2. Consolidação de edições `pending` e restauração exata no Desfazer

- **Decision**: Armazenar tanto `old_value` (valor normalizado para o contrato do `horizon_etl`, ex.: `"campus:serra"`) quanto `old_raw_value` (valor bruto exato gravado na coluna SQLite de `hv2_*` antes da edição, ex.: `[{"id": 1, "name": "Serra"}]`). Quando o curador edita novamente um campo que já possui operação `pending` para o mesmo `(entity_type, horizon_id, field)`, consolidar na operação existente preservando `old_value` e `old_raw_value` originais; se `new_value == old_value`, remover a operação `pending`. Ao desfazer uma operação `pending`, restaurar a coluna local para `old_raw_value` e excluir a operação na mesma transação SQLite.
- **Rationale**:
  - Atende integralmente à Clarificação Q1 e FR-004/FR-005/FR-010.
  - Preservar `old_raw_value` garante que, ao desfazer uma correção de campo relacional (como `campus`), a tabela local `hv2_*` volta ao JSON original de exibição sem perda de metadados visuais.
- **Alternatives considered**:
  - Reconstruir `old_raw_value` apenas a partir de `old_value` no momento do Desfazer: rejeitado porque formatos JSON originais variam entre objeto e array (`{"id":...}` vs `[{"id":...}]`) e o registro de destino pode ter mudado.

## R3. Campos relacionais (`campus`, `research_group`, `organization`) por `horizon_id`

- **Decision**:
  - Mapear os campos relacionais editáveis na aba Horizon v2:
    - `campus` → tabela `hv2_campuses` (`route = "campuses"`, `entity_type = "campus"`)
    - `research_group` → tabela `hv2_research_groups` (`route = "groups"`, `entity_type = "research_group"`)
    - `organization` → tabela `hv2_organizations` (`route = "organizations"`, `entity_type = "organization"`)
  - No backend (`curation_domain.rs`), ao salvar um campo relacional, extrair o `horizon_id` do valor atual (via consulta na tabela de destino pelo `id` presente no JSON local) para preencher `old_value`, validar que o registro de destino selecionado possui `horizon_id` não vazio (FR-008), gravar esse `horizon_id` em `new_value` e atualizar o JSON local na linha `hv2_*` com `{id, name, horizon_id}` (preservando se a coluna usa objeto ou array).
  - No front-end (`EntityForm.jsx`), quando `showHorizonId` estiver ativo em modo edição, exibir um seletor dropdown para campos relacionais (`campus`, `research_group`, `organization`) populado via `/horizon-v2/curation/relational-options?target=...` com `Nome (horizon_id)`.
- **Rationale**: Atende diretamente à Clarificação Q3 e ao caso de uso principal da Issue #5 ("professor no campus errado"), garantindo que o curador nunca precise digitar `horizon_id` manualmente nem grave nomes/IDs numéricos em `new_value`.
- **Alternatives considered**:
  - Campo de texto livre para digitar `horizon_id`: rejeitado na Clarificação Q3 por ser propenso a erro de digitação.

## R4. Autor da operação (`author`)

- **Decision**: Obter `author` diretamente de `state.require_session()?.username` em `src-tauri/src/commands.rs`, nunca confiando em um campo `author` enviado pelo front-end.
- **Rationale**: Garante autenticidade da trilha de auditoria e segue o Princípio VI (lógica de negócio e regras de segurança residem em Rust).
- **Alternatives considered**:
  - Receber `author` do front-end: rejeitado por ser desnecessário e facilmente forjável.

## R5. Navegação e tela dedicada de Operações de Curadoria

- **Decision**: Criar `frontend/src/components/CurationOperationsPage.jsx` e a página Astro `frontend/src/pages/horizon/curadoria.astro`, vinculada no menu lateral de `frontend/src/layouts/HorizonDashboard.astro` (apenas na aba Horizon v2).
- **Rationale**: Mantém isolamento total em relação às demais abas (FR-011) e segue exatamente o padrão já usado em `/horizon/assistente` e demais páginas de `/horizon/*`.
