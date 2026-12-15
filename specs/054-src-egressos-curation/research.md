# Research: Curadoria para Extensões (SRC) e Egressos-Dados

**Feature**: `054-src-egressos-curation` (Issue #17)  
**Date**: 2026-12-15

## Decisions

### R1 — Tabela dedicada `project_curation_operations` (Migração `012_project_curation_operations.sql`)
- **Decision**: Criar a tabela `project_curation_operations` na migração `012_project_curation_operations.sql` (e incluí-la em `IDEMPOTENT_TABLE_MIGRATIONS` em `src-tauri/src/db.rs`), mantendo `hv2_curation_operations` intacta e isolada para o Horizon v2.
- **Rationale**: `src` (`acao_id`, `processo`) e `egressos_dados` (`slug`, além do status `pending_removal`) possuem identificadores e contratos distintos do `horizon_id` do Horizon v2. Uma tabela dedicada evita acoplar chaves específicas do Horizon e preserva 100% de retrocompatibilidade.
- **Alternatives considered**: Reaproveitar `hv2_curation_operations` com colunas extras — rejeitado para não misturar domínios nem arriscar regressões nas specs 045–052.

### R2 — Módulo de domínio unificado `src-tauri/src/project_curation.rs`
- **Decision**: Criar `src-tauri/src/project_curation.rs` reutilizando `curation_domain::detect_pii_in_text`, `sanitize_public_author`, `SkippedCurationOperation` e `CurationStatusCounts`, concentrando ali:
  1. `src` (`extensoes`): allowlist de 6 campos (`Campus`, `Coordenador(a)`, `Natureza`, `Tipo ação`, `Grande área conhecimento`, `Área temática principal`), identificação por `acao_id` (1..7 dígitos) + `processo`, remoção de marcador `"(inferida)"` de `old_value`, limite de 500 caracteres, validação de `new_value` contra valores existentes na tabela local `src_acoes` (ou nome e sobrenome válido em `Coordenador(a)`), 10 chaves exatas e barreira LGPD.
  2. `egressos_dados`: allowlist de 3 campos (`cargo_atual`, `empresa_atual`, `local_atual`), identificação por `slug`, validação de `new_value` (1..160 chars, linha única, sem controle/invisíveis, e-mail, telefone, valor monetário, `<`, `>`, código de cor hex, nem nome completo de pessoa presente em `egressos_dados_rows`), 9 chaves exatas e barreira LGPD.
- **Rationale**: Mantém toda regra de negócio, SQL e validação no núcleo Rust (Princípio VI da Constituição), sem duplicação entre `src_domain.rs`, `egressos_dados_domain.rs` e o front-end.
- **Alternatives considered**: Espalhar lógica de validação no JS e em vários módulos — rejeitado pela Constituição e por risco de divergência dos contratos.

### R3 — Envio exclusivo do arquivo de curadoria e bloqueio do projeto `egressos`
- **Decision**:
  - Em `sync_domain.rs`: `check_upload_allowed("egressos")` passa a retornar erro orientando usar `egressos_dados`; adicionar constantes de caminho padrão `DEFAULT_SRC_CURATION_PATH = "estado/curadoria.json"` e `DEFAULT_EGRESSOS_DADOS_CURATION_PATH = "data/curadoria.json"`, além de `DEFAULT_SRC_REPORT_URL = "https://ifesserra-lab.github.io/extensoes/api/curadoria_relatorio.json"`.
  - Em `sync_github.rs`: substituir o envio dos dados inteiros em `github_upload` (`src` e `egressos_dados`) por `upload_src_curation_with_options` e `upload_egressos_dados_curation_with_options`, com união por `op_id` sobre o arquivo remoto da branch base, validação exclusiva de `pending` (não bloqueante) e suporte a `pending_removal` no `egressos_dados` (removendo os `op_id`s marcados da lista publicada e mantendo `operations: []` quando vazia).
- **Rationale**: Atende integralmente aos contratos de `extensoes` e `egressos-dados` e impede perda de dados no projeto `egressos`.
- **Alternatives considered**: Manter opção de envio completo em paralelo — rejeitado explicitamente pela Issue #17 ("Nenhum dos dois projetos envia mais os dados inteiros").

### R4 — Reconciliação automática e sob demanda de `curadoria_relatorio.json`
- **Decision**:
  - Reconciliar automaticamente durante `download_src_file` (buscando `DEFAULT_SRC_REPORT_URL` em modo non-blocking se offline/404) e `download_egressos_dados_repo` (buscando `data/curadoria_relatorio.json` na mesma branch/ref via `GitHubClient`), atualizando os status locais (`applied`, `already_matched`, `conflict` com `source_value`, `superseded`, `invalid` com `reason`, `missing_record`) e reaplicando operações abertas (`pending`, `sent`, `conflict`) sobre a base importada.
  - Expor comando `project_curation_refresh_report` (rota `/curation/operations/refresh-report?project=...`) para o botão **"Atualizar relatório"** na tela de Operações.
- **Rationale**: Garante consistência imediata após download e autonomia ao curador entre rodadas.

### R5 — Interface de curadoria (`ProjectCurationOperationsPage.jsx`) e formulários condicionais
- **Decision**: Criar `ProjectCurationOperationsPage.jsx` + páginas `/src/curadoria.astro` e `/egressos-dados/curadoria.astro` (reutilizando o padrão visual de `CurationOperationsPage.jsx`), adicionar botão **"Atualizar relatório"** e ação **"Remover no próximo envio"** (para `sent`/`applied`/`conflict` no `egressos_dados`), exigir motivo condicional nos formulários de `SrcAcoesPage.jsx` e `EgressosDadosTablesPage.jsx` apenas quando campos aceitos mudam, e renderizar `SyncPanel` do `egressos` sem controles de envio (`allowUpload={false}`) com aviso explícito.
- **Rationale**: Experiência consistente entre Horizon, Extensões e Egressos-Dados com alterações localizadas em `api.js` e nos componentes correspondentes.
