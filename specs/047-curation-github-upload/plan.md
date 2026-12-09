# Implementation Plan: Envio de Operações de Curadoria ao `horizon_etl` (`horizon_curations.json`)

**Branch**: `047-curation-github-upload` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/047-curation-github-upload/spec.md` (Issue #7 — Curadoria como fonte de verdade 4/5)

## Summary

Substituir o envio de ZIP editado no projeto `horizon_v2` pela publicação exclusiva do arquivo de curadoria `data/curation/horizon_curations.json` (`{"format_version": 1, "operations": [...]}` ordenado por `created_at` crescente): adicionar validação pré-envio da allowlist da spec 046 e barreira LGPD (CPF, telefone, e-mail + sanitização de `author`) em `curation_domain.rs`, ajustar `sync_domain.rs` para exigir `.json` no `horizon_v2` com migração automática de caminhos `.zip` legados para `data/curation/horizon_curations.json`, implementar `upload_horizon_v2_curation_with_options` em `sync_github.rs` (com leitura/união por `op_id` do arquivo já existente na branch base e promoção `pending → sent` somente após confirmação do commit), e atualizar `commands.rs`, `SyncPanel.jsx` e `CurationOperationsPage.jsx`.

## Technical Context

**Language/Version**: Rust (edition 2021, MSRV 1.77.2) + JavaScript/React (Astro/Tailwind front-end)  
**Primary Dependencies**: `rusqlite = "0.32"`, `serde_json = "1.0"`, `reqwest = "0.12"`, `base64 = "0.22"`, `tauri = "2.11.3"`, `wiremock = "0.6"` (dev) — **nenhuma nova dependência e nenhuma nova migração SQLite**  
**Storage**: Reuso direto de `hv2_curation_operations` (migração `011`) + `sync_config.json`  
**Testing**: `cargo test` (unitários + `wiremock` offline sem rede real) e `npm --prefix frontend test` (`Vitest`)  
**Target Platform**: Desktop Linux e Windows (Tauri 2.0)  
**Project Type**: Desktop app (núcleo Rust Tauri 2.0 + front-end Astro/React embarcado)  
**Performance Goals**: Validação spec 046 + LGPD local em <5 ms antes de qualquer chamada de rede  
**Constraints**: Zero vazamento de PII (LGPD) em repositório público; zero promoção `pending → sent` em caso de falha; download `.zip` do `horizon_v2` e uploads de `horizon` legado, `src`, `egressos` e `egressos_dados` intocados  
**Scale/Scope**: Extensão de `curation_domain.rs`, `sync_domain.rs`, `sync_github.rs`, `commands.rs`, `SyncPanel.jsx` e `CurationOperationsPage.jsx`

## Constitution Check

| Princípio | Status (Pré-Design) | Status (Pós-Design) | Justificativa |
|-----------|---------------------|---------------------|---------------|
| **I. TDD Obrigatório** | ✅ PASS | ✅ PASS | Testes escritos primeiro para validação spec 046/LGPD, `sync_domain`, `wiremock` em `sync_github`, `SyncPanel` e `CurationOperationsPage`. |
| **II. Paridade Funcional Antes de Melhoria** | ✅ PASS | ✅ PASS | Horizon legado (`.zip`), SRC, Egressos e Egressos — Dados permanecem 100% intocados. |
| **III. Testes Rigorosos (Rust e Front-end)** | ✅ PASS | ✅ PASS | Cobertura automatizada completa com `wiremock` (sem rede real) e `Vitest`. |
| **IV. CRUD Completo e Operações Diretas** | ✅ PASS | ✅ PASS | Curador envia correções em 1 clique por nova branch pronta para PR. |
| **V. Aplicação Desktop Local e Autocontida** | ✅ PASS | ✅ PASS | Zero dependências externas, validação 100% offline antes da chamada à API do GitHub. |
| **VI. Lógica de Negócio em Rust** | ✅ PASS | ✅ PASS | Validação spec 046, detector LGPD, união remota por `op_id`, serialização JSON e promoção `pending → sent` residem integralmente em `src-tauri/src/`. |

## Project Structure

### Documentation (this feature)

```text
specs/047-curation-github-upload/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── curation-github-upload.md
└── tasks.md
```

### Source Code (repository root)

```text
src-tauri/src/
├── curation_domain.rs          # Validação spec 046, barreira LGPD, sanitize_public_author, build_curations_json, mark_operations_sent
├── sync_domain.rs              # DEFAULT_HORIZON_V2_CURATION_PATH, validate_path (.json para horizon_v2), migração automática de .zip
├── sync_github.rs              # fetch_file_bytes, upload_horizon_v2_curation_with_options, sent_operations em UploadResult
└── commands.rs                 # sync_upload("horizon_v2") chamando upload_horizon_v2_curation_with_options

frontend/src/components/
├── SyncPanel.jsx               # Placeholder data/curation/horizon_curations.json e feedback de sent_operations no horizon_v2
└── CurationOperationsPage.jsx  # Atalho "Enviar correções ao GitHub" quando houver operações pending
```

## Complexity Tracking

Nenhuma violação da constituição a justificar.
