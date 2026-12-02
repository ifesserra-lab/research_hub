# IPC Commands Contract: Bolsistas × Cota × Sexo (`043-listagens-cota`)

**Feature**: `043-listagens-cota`  
**Date**: 2026-12-02  
**Estruturas**: [data-model.md §3](../data-model.md)

> **Regra de Segurança (`FR-022`, `SC-007`)**: todos os comandos abaixo executam `state.require_egressos_dados_session()?` **na primeira linha**, antes de qualquer diálogo, leitura de arquivo ou acesso ao banco, recusando chamadas sem a sessão `egressos-dados` ativa (`AppError::OrgUnauthorized`, `kind: "org_unauthorized"`; sem login local: `AppError::Unauthenticated`). O teste `session_is_checked_before_any_file_dialog_or_user_file_read` (`commands.rs`) cobre a ordem; testes de integração chamam cada função de comando sem sessão e esperam o erro.
>
> **Regra de Privacidade (`FR-018`, `SC-006`)**: nenhuma resposta agregada contém matrícula, data de nascimento, rótulo bruto de cota ou nome. Apenas `listagens_cota_list_review` devolve nomes — de bolsistas, vindos do Horizon v2.

Todos os comandos são `#[tauri::command(async)]` e registrados em `lib.rs` (`generate_handler!`).

## 1. `listagens_cota_status`

- **Arguments**: `{}`
- **Returns**: `ListagensStatusView`
- **Erros**: `org_unauthorized`, `unauthenticated`.
- **Notas**: barato; usado para o estado vazio (FR-028) e para pré-preencher a pasta sugerida (R15).

## 2. `listagens_cota_import`

- **Arguments**: `{ paths: Option<Vec<String>>, selecao: Option<String> }`
  - `paths` não vazio → cada item pode ser uma pasta (lê os `listagem_AAAA_S.xlsx` dela, sem recursão) ou um arquivo.
  - `paths` ausente/vazio → diálogo nativo **após o gate**: `selecao = "arquivos"` abre `pick_files` com filtro `xlsx`; qualquer outro valor (padrão `"pasta"`) abre `pick_folder`, iniciando em `pasta_sugerida` quando existir.
- **Returns**: `Option<ListagensImportSummary>` — `null` se o usuário cancelar o diálogo.
- **Evento de progresso**: `listagens-cota-import://progress` com `{ fase: "lendo" | "consolidando" | "gravando" | "concluido", arquivo: Option<String>, arquivos_feitos: usize, arquivos_total: usize }` (nome do arquivo apenas, sem caminho).
- **Erros**:
  - `validation`: pasta inexistente/ilegível; nenhum arquivo válido; todos os arquivos rejeitados — **base anterior preservada** (FR-007).
  - `database`/`io`: falha durante a gravação — transação desfeita, base anterior preservada.
- **Semântica**: substitui integralmente `lc_*` (FR-006); arquivos rejeitados/ignorados não interrompem os válidos (US1-6).

## 3. `listagens_cota_get_view`

- **Arguments**: `{ filtro: Option<String>, limiar: Option<u32> }`
  - `filtro` ∈ `"todas"` (padrão) | `"remunerada"` | `"voluntaria"`; outro valor → `validation`.
  - `limiar` efetivo = `max(5, limiar.unwrap_or(5))`.
- **Returns**: `CotaSexoView`
  - `estado = "sem_listagens"` quando `lc_*` vazias; `"sem_bolsistas"` quando não há orientações com bolsa no Horizon v2; `"dados_insuficientes"` quando todas as células internas de T1 do recorte ficam suprimidas; senão `"ok"`.
- **Garantias**:
  - A supressão é calculada **conjuntamente** para os 3 recortes e só então o recorte pedido é devolvido (trocar o filtro não permite deduzir células — research R10).
  - `cobertura.vinculados + ambiguos + bolsa_anterior + sem_correspondencia == cobertura.total_bolsistas` (SC-005).
  - Células `primaria`/`complementar` têm `valor: null`.
- **Erros**: `org_unauthorized`, `unauthenticated`, `validation`.

## 4. `listagens_cota_list_review`

- **Arguments**: `{ filtro: Option<String>, situacao: Option<String> }`
  - `situacao` ∈ `"ambiguo"` | `"bolsa_anterior"` | `"sem_correspondencia"` | ausente (todas as três).
- **Returns**: `Vec<RevisaoItem>` ordenado por `situacao`, depois `nome_bolsista` normalizado, depois `person_id`.
- **Garantias**: nunca inclui matrícula, nascimento, cota, nem nome de pessoa da listagem; ambíguos trazem apenas a quantidade e os cursos dos candidatos (US5-1).
- **Erros**: `org_unauthorized`, `unauthenticated`, `validation`.

## 5. `listagens_cota_clear`

- **Arguments**: `{}`
- **Returns**: `ListagensClearSummary`
- **Semântica**: transação com `PRAGMA secure_delete = ON` apagando as 4 tabelas `lc_*`, seguida de `VACUUM` (FR-025). Idempotente (segunda chamada devolve zeros).
- **Erros**: `org_unauthorized`, `unauthenticated`, `database`.

## 6. Comandos existentes afetados (sem mudança de contrato)

| Comando | Mudança interna | Garantia |
|---------|-----------------|----------|
| `import_canonical_zip`, `import_horizon_v2_zip`, `import_src_json`, `import_egressos_dir`, `egressos_dados_import_dir`, `github_download`, `egressos_dados_sync_download` (todos que criam snapshot) | `import::snapshot_with_prefix` higieniza `lc_*` na cópia | Nenhum snapshot `.db` contém dados de listagens (R14) |
| `export_canonical_zip`, `export_horizon_v2_zip`, `export_src_json`, `export_egressos_dir`, `egressos_dados_export_dir`, `github_upload`, `egressos_dados_sync_upload` | nenhuma | Testes de sentinela provam ausência de `lc_*` |
| `ai_send_message`, `ai_list_messages` | nenhuma | Teste de sentinela sobre `build_workspace_context` em todos os escopos |
