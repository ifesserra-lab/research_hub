# Research: Envio de Operações de Curadoria ao `horizon_etl` (`horizon_curations.json`)

**Feature**: `047-curation-github-upload` (Issue #7 — Curadoria como fonte de verdade 4/5)  
**Date**: 2026-12-09  
**Spec**: [spec.md](./spec.md)

## R1. Caminho padrão e transição de configurações antigas `.zip` no `horizon_v2`

- **Decision**: Alterar `sync_domain::validate_path` para que `horizon_v2` exija extensão `.json` (como `src`), mantendo `horizon` legado exigindo `.zip`. Em `sync_domain::effective_project_config("horizon_v2", &file)`, se o caminho salvo estiver vazio ou terminar em `.zip`, assumir automaticamente `DEFAULT_CURATION_PATH = "data/curation/horizon_curations.json"`.
- **Rationale**: Atende diretamente à Clarificação Q2 e FR-001 sem quebrar usuários que já tinham salvo `data/exports/exports_canonical.zip` antes desta versão, enquanto o download de `horizon_v2` continua aceitando `.zip` normalmente.
- **Alternatives considered**:
  - Quebrar com erro pedindo edição manual do caminho: rejeitado na Clarificação Q2.

## R2. União sem duplicatas com `horizon_curations.json` já existente na branch base remota

- **Decision**: Adicionar `GitHubClient::fetch_file_bytes(owner, repo, branch, path) -> Result<Option<Vec<u8>>, AppError>` usando `GET /repos/{owner}/{repo}/contents/{path}?ref={branch}` (retornando `Ok(None)` em `404` e decodificando base64 em `200`). Antes de publicar, `build_curations_json` faz a união por `op_id` entre as operações remotas existentes e as operações locais, ordenando tudo por `(created_at ASC, op_id ASC)`.
- **Rationale**: Atende à Clarificação Q1, protegendo fluxos multi-curador onde outra máquina já teve um PR aceito na branch `main` do `horizon_etl`.
- **Alternatives considered**:
  - Sobrescrever cegamente o arquivo remoto apenas com a tabela local: rejeitado na Clarificação Q1 por risco de perder correções de outros curadores.

## R3. Validação da lista aceita pela spec 046 e barreira LGPD sem novas crates

- **Decision**: Implementar em Rust puro (zero novas dependências em `Cargo.toml`) dentro de `src-tauri/src/curation_domain.rs`:
  - `validate_operation_for_etl`: verifica `op_id`, `reason`, allowlist de `set_field` (`person.campus`, `research_group.campus`, `initiative.campus` com prefixo `campus:`; `person.name`, `organization.name` não vazios; `initiative.status` ∈ `{"Active", "Concluded", "In Progress", "Cancelled", "Unknown"}`) e allowlist de `merge` (`person`, `organization`, `research_group`).
  - `detect_pii_in_text`: detector determinístico em Rust puro (sem precisar de crate `regex`) que identifica:
    - **CPF**: padrão `NNN.NNN.NNN-NN` ou sequência isolada de exatamente 11 dígitos numéricos (delimitada por não-dígitos, evitando falso positivo em Lattes de 16 dígitos ou anos de 4 dígitos).
    - **Telefone**: padrão `(DD) 9NNNN-NNNN` / `(DD) NNNN-NNNN`, `+55 ...`, ou `DD 9NNNN-NNNN` / `9NNNN-NNNN` (evitando falso positivo em números de portaria curtos como `123/2024`).
    - **E-mail**: token contendo `usuario@dominio.tld`.
  - `sanitize_public_author`: remove `@dominio` de usernames em formato de e-mail antes de gravar no JSON público.
- **Rationale**: Mantém o binário leve e sem novas dependências, 100% testável com casos positivos e negativos (sem falsos positivos).
- **Alternatives considered**:
  - Adicionar crate `regex`: desnecessário para 3 padrões determinísticos simples; evita aumentar tempo de compilação.

## R4. Transição `pending → sent` somente após confirmação do commit remoto

- **Decision**: `upload_horizon_v2_curation_with_options` coleta os `op_id` das operações `pending` incluídas, valida tudo localmente, mescla com o remoto (se existir), envia via `upload_horizon_export_with_options`, e **somente** após `Ok(res)` executa `curation_domain::mark_operations_sent(conn, &pending_ids)`.
- **Rationale**: Garante SC-003 (zero promoção indevida em caso de falha de rede, conflito ou token inválido).
