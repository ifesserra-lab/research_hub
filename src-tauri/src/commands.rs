//! IPC surface (SEP-017). Thin: validate, delegate, return. No logic here.
//!
//! `#[tauri::command(async)]` runs these synchronous bodies off the main thread,
//! which is what makes the blocking rusqlite driver comfortable (AD-08).

use crate::crud::{self, Page, Record};
use crate::error::AppError;
use crate::state::AppState;
use tauri::State;

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn list_entities(
    state: State<'_, AppState>,
    entity: String,
    limit: Option<i64>,
    offset: Option<i64>,
    search: Option<String>,
    sort: Option<String>,
    order: Option<String>,
    filters: Option<String>,
) -> Result<Page, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::list_filtered(
        &conn,
        &entity,
        limit,
        offset,
        search.as_deref(),
        sort.as_deref(),
        order.as_deref(),
        filters.as_deref(),
    )
}

#[tauri::command(async)]
pub fn get_entity(state: State<'_, AppState>, entity: String, id: i64) -> Result<Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::get(&conn, &entity, id)
}

#[tauri::command(async)]
pub fn create_entity(
    state: State<'_, AppState>,
    entity: String,
    payload: Record,
) -> Result<Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::create(&conn, &entity, &payload)
}

#[tauri::command(async)]
pub fn update_entity(
    state: State<'_, AppState>,
    entity: String,
    id: i64,
    payload: Record,
) -> Result<Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::update(&conn, &entity, id, &payload)
}

/// Returns unit, which reaches JavaScript as `null`. That is what removes the
/// spurious error dialog on every successful delete (FR-013): the current
/// `apiFetch` parses a 204 empty body and throws before checking the status.
#[tauri::command(async)]
pub fn delete_entity(state: State<'_, AppState>, entity: String, id: i64) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::delete(&conn, &entity, id)
}

// ------------------------------------------------ Horizon v2 CRUD (SEP-039)

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn hv2_list_entities(
    state: State<'_, AppState>,
    entity: String,
    limit: Option<i64>,
    offset: Option<i64>,
    search: Option<String>,
    sort: Option<String>,
    order: Option<String>,
    filters: Option<String>,
) -> Result<Page, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::hv2_list_filtered(
        &conn,
        &entity,
        limit,
        offset,
        search.as_deref(),
        sort.as_deref(),
        order.as_deref(),
        filters.as_deref(),
    )
}

#[tauri::command(async)]
pub fn hv2_get_entity(
    state: State<'_, AppState>,
    entity: String,
    id: i64,
) -> Result<Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::hv2_get(&conn, &entity, id)
}

#[tauri::command(async)]
pub fn hv2_get_by_horizon_id(
    state: State<'_, AppState>,
    entity: String,
    horizon_id: String,
) -> Result<Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::hv2_get_by_horizon_id(&conn, &entity, &horizon_id)
}

#[tauri::command(async)]
pub fn hv2_create_entity(
    state: State<'_, AppState>,
    entity: String,
    payload: Record,
) -> Result<Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::hv2_create(&conn, &entity, &payload)
}

#[tauri::command(async)]
pub fn hv2_update_entity(
    state: State<'_, AppState>,
    entity: String,
    id: i64,
    payload: Record,
    reason: Option<String>,
) -> Result<Record, AppError> {
    let session = state.require_session()?;
    let mut conn = state.db()?;
    crate::curation_domain::apply_set_field_edit(
        &mut conn,
        &entity,
        id,
        &payload,
        reason.as_deref().unwrap_or(""),
        &session.username,
    )
}

#[tauri::command(async)]
pub fn hv2_list_curation_operations(
    state: State<'_, AppState>,
    status: Option<String>,
) -> Result<crate::curation_domain::CurationOperationsList, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::curation_domain::list_operations(&conn, status.as_deref())
}

#[tauri::command(async)]
pub fn hv2_undo_curation_operation(
    state: State<'_, AppState>,
    op_id: String,
) -> Result<(), AppError> {
    state.require_session()?;
    let mut conn = state.db()?;
    crate::curation_domain::undo_pending_operation(&mut conn, &op_id)
}

#[tauri::command(async)]
pub fn project_curation_list_operations(
    state: State<'_, AppState>,
    project: String,
    status: Option<String>,
) -> Result<crate::project_curation::ProjectCurationOperationsList, AppError> {
    if project == "egressos_dados" {
        state.require_egressos_dados_session()?;
    } else {
        state.require_session()?;
    }
    let conn = state.db()?;
    crate::project_curation::list_project_operations(&conn, &project, status.as_deref())
}

#[tauri::command(async)]
pub fn project_curation_undo_operation(
    state: State<'_, AppState>,
    project: String,
    op_id: String,
) -> Result<(), AppError> {
    if project == "egressos_dados" {
        state.require_egressos_dados_session()?;
    } else {
        state.require_session()?;
    }
    let mut conn = state.db()?;
    crate::project_curation::undo_or_discard_project_operation(&mut conn, &project, &op_id)
}

#[tauri::command(async)]
pub fn project_curation_mark_removal(
    state: State<'_, AppState>,
    project: String,
    op_id: String,
) -> Result<(), AppError> {
    if project == "egressos_dados" {
        state.require_egressos_dados_session()?;
    } else {
        state.require_session()?;
    }
    let mut conn = state.db()?;
    crate::project_curation::mark_operation_pending_removal(&mut conn, &project, &op_id)
}

#[tauri::command(async)]
pub async fn project_curation_refresh_report(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
) -> Result<crate::project_curation::ProjectReportReconcileSummary, AppError> {
    if project == "egressos_dados" {
        state.require_egressos_dados_session()?;
    } else {
        state.require_session()?;
    }
    let data_dir = app_data_dir(&app)?;
    let config = crate::sync_domain::load_config(&data_dir)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        config.token,
    );
    let mut conn = state.etl_connection()?;
    match project.as_str() {
        "src" => crate::sync_github::refresh_src_curation_report(&mut conn, None, &client).await,
        "egressos_dados" => {
            crate::sync_github::refresh_egressos_dados_curation_report(
                &mut conn,
                &data_dir,
                None,
                &client,
            )
            .await
        }
        other => Err(AppError::Validation(format!(
            "Projeto inválido para relatório de curadoria: '{other}'."
        ))),
    }
}

#[tauri::command(async)]
pub fn hv2_relational_options(
    state: State<'_, AppState>,
    target: String,
) -> Result<Vec<crate::curation_domain::RelationalOption>, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::curation_domain::list_relational_options(&conn, &target)
}

#[tauri::command(async)]
pub fn hv2_delete_entity(
    state: State<'_, AppState>,
    entity: String,
    id: i64,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crud::hv2_delete(&conn, &entity, id)
}

#[derive(serde::Serialize)]
pub struct LoginResult {
    /// Kept only so the existing LoginForm keeps working unchanged; it carries
    /// no cryptographic meaning in a local app. Real sessions arrive in SEP-021.
    pub access_token: String,
    pub token_type: String,
}

#[tauri::command(async)]
pub fn login(
    state: State<'_, AppState>,
    email: String,
    password: String,
) -> Result<LoginResult, AppError> {
    {
        let conn = state.db()?;
        crate::auth::verify_credentials(&conn, &email, &password)?;
    }
    state.open_session(&email)?;
    Ok(LoginResult {
        access_token: "local-session".into(),
        token_type: "bearer".into(),
    })
}

#[tauri::command(async)]
pub fn register(
    state: State<'_, AppState>,
    email: String,
    password: String,
    password_confirm: String,
) -> Result<(), AppError> {
    let conn = state.db()?;
    crate::auth::register_admin(&conn, &email, &password, &password_confirm)
}

// ---------------------------------------------------------------- data import


/// Import the canonical archive (SEP-018).
///
/// The dialog is opened here, in Rust (decision Q1), so the frontend needs no
/// filesystem permission at all. `path` is accepted for the drag-and-drop path,
/// where the window already knows the file.
#[tauri::command(async)]
pub fn import_canonical_zip(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::import::ImportSummary>, AppError> {
    // SEP-031 B-07: a sessão é verificada antes de abrir diálogo ou ler arquivo.
    state.require_session()?;
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    let chosen = match path {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            let picked = app
                .dialog()
                .file()
                .add_filter("Pacote canônico", &["zip"])
                .blocking_pick_file();
            // Dismissing the dialog is a no-op, not an error (FR-001).
            match picked {
                Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
                None => return Ok(None),
            }
        }
    };

    if !crate::import::looks_like_zip(&chosen) {
        return Err(AppError::Internal(
            "Apenas arquivos .zip contendo .parquet são aceitos.".into(),
        ));
    }

    let bytes = std::fs::read(&chosen)?;
    let data_dir = app_data_dir(&app)?;

    // Own connection: the import runs for seconds and must not hold the lock
    // the interface uses (FR-013).
    let mut conn = state.etl_connection()?;
    let summary = crate::import::import_archive(&mut conn, &bytes, &data_dir, |t| {
        let _ = app.emit("import://progress", t);
    })?;

    Ok(Some(summary))
}

fn app_data_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_data_dir()
        .map_err(|e| AppError::Internal(format!("diretório de dados indisponível: {e}")))
}

/// Export the curated base (SEP-019). Save dialog opened in Rust (Q1).
#[tauri::command(async)]
pub fn export_canonical_zip(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<crate::export::ExportSummary>, AppError> {
    // SEP-031 B-07: a sessão é verificada antes de abrir diálogo ou ler arquivo.
    state.require_session()?;
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    let target = match app
        .dialog()
        .file()
        .set_file_name(crate::export::DEFAULT_FILENAME)
        .add_filter("Pacote canônico", &["zip"])
        .blocking_save_file()
    {
        Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
        None => return Ok(None),
    };

    let data_dir = app_data_dir(&app)?;
    let original = std::fs::read(data_dir.join(crate::import::ORIGINAL_ARCHIVE)).ok();

    let conn = state.etl_connection()?;
    let (bytes, tables, preserved) =
        crate::export::build_archive(&conn, original.as_deref(), |t| {
            let _ = app.emit("export://progress", t);
        })?;

    let parquet_path = crate::export::write_dual_horizon_export(&target, &bytes)?;

    Ok(Some(crate::export::ExportSummary {
        tables,
        preserved_entries: preserved,
        path: target.display().to_string(),
        parquet_path: Some(parquet_path.display().to_string()),
    }))
}

/// Import the canonical archive into the isolated Horizon v2 workspace (`hv2_*` tables) (SEP-039).
#[tauri::command(async)]
pub fn import_horizon_v2_zip(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::import::ImportSummary>, AppError> {
    // SEP-031 B-07: a sessão é verificada antes de abrir diálogo ou ler arquivo.
    state.require_session()?;
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    let chosen = match path {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            let picked = app
                .dialog()
                .file()
                .add_filter("Pacote canônico", &["zip"])
                .blocking_pick_file();
            match picked {
                Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
                None => return Ok(None),
            }
        }
    };

    if !crate::import::looks_like_zip(&chosen) {
        return Err(AppError::Internal(
            "Apenas arquivos .zip contendo dados canônicos são aceitos.".into(),
        ));
    }

    let bytes = std::fs::read(&chosen)?;
    let data_dir = app_data_dir(&app)?;

    let mut conn = state.etl_connection()?;
    let summary = crate::import::import_horizon_v2_archive(&mut conn, &bytes, &data_dir, |t| {
        let _ = app.emit("horizon-v2-import://progress", t);
    })?;

    Ok(Some(summary))
}

/// Export the curated Horizon v2 base (`hv2_*` tables) preserving `horizon_v2_original.zip` entries (SEP-039).
#[tauri::command(async)]
pub fn export_horizon_v2_zip(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<crate::export::ExportSummary>, AppError> {
    // SEP-031 B-07: a sessão é verificada antes de abrir diálogo ou ler arquivo.
    state.require_session()?;
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    let target = match app
        .dialog()
        .file()
        .set_file_name(crate::export::DEFAULT_FILENAME)
        .add_filter("Pacote canônico", &["zip"])
        .blocking_save_file()
    {
        Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
        None => return Ok(None),
    };

    let data_dir = app_data_dir(&app)?;
    let original = std::fs::read(data_dir.join(crate::import::HORIZON_V2_ORIGINAL_ARCHIVE)).ok();

    let conn = state.etl_connection()?;
    let (bytes, tables, preserved) =
        crate::export::build_horizon_v2_archive(&conn, original.as_deref(), |t| {
            let _ = app.emit("horizon-v2-export://progress", t);
        })?;

    let parquet_path = crate::export::write_dual_horizon_export(&target, &bytes)?;

    Ok(Some(crate::export::ExportSummary {
        tables,
        preserved_entries: preserved,
        path: target.display().to_string(),
        parquet_path: Some(parquet_path.display().to_string()),
    }))
}

// ------------------------------------------------------------------- SRC (033)

/// Import the SRC consolidated JSON (SEP-033, FR-006..009). Dialog opened in
/// Rust like the canonical import; own connection so the UI lock stays free.
#[tauri::command(async)]
pub fn import_src_json(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::src_domain::SrcImportSummary>, AppError> {
    // SEP-031 B-07: a sessão é verificada antes de abrir diálogo ou ler arquivo.
    state.require_session()?;
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    let chosen = match path {
        Some(p) => std::path::PathBuf::from(p),
        None => {
            let picked = app
                .dialog()
                .file()
                .add_filter("Consolidado do SRC", &["json"])
                .blocking_pick_file();
            match picked {
                Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
                None => return Ok(None),
            }
        }
    };

    let text = std::fs::read_to_string(&chosen)?;
    let data_dir = app_data_dir(&app)?;

    let _ = app.emit("src-import://progress", "carregando consolidado");
    let mut conn = state.etl_connection()?;
    let summary = crate::src_domain::import(&mut conn, &text, &data_dir)?;
    let _ = app.emit("src-import://progress", "importação concluída");

    Ok(Some(summary))
}

/// Export the SRC base as a consolidated JSON (SEP-033, FR-014). Same dialog
/// discipline: save dialog in Rust, front-end never touches the filesystem.
#[tauri::command(async)]
pub fn export_src_json(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<crate::src_domain::SrcExportSummary>, AppError> {
    // SEP-031 B-07: a sessão é verificada antes de abrir diálogo ou ler arquivo.
    state.require_session()?;
    use tauri_plugin_dialog::DialogExt;

    let target = match app
        .dialog()
        .file()
        .set_file_name("src_consolidado.json")
        .add_filter("Consolidado do SRC", &["json"])
        .blocking_save_file()
    {
        Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
        None => return Ok(None),
    };

    let conn = state.etl_connection()?;
    let json = crate::src_domain::export(&conn)?;
    std::fs::write(&target, json)?;

    let counts = crate::src_domain::export_summary(&conn)?;
    Ok(Some(crate::src_domain::SrcExportSummary {
        total_acoes: counts.0,
        total_participacoes: counts.1,
        path: target.display().to_string(),
    }))
}

// SEP-033 / US3: curadoria das ações e participações. Mesma disciplina do
// CRUD genérico (validar, delegar, retornar), porém sempre nos comandos
// dedicados — o caminho do Horizon fica invariante (R6).

#[tauri::command(async)]
pub fn src_list_acoes(
    state: State<'_, AppState>,
    limit: Option<i64>,
    offset: Option<i64>,
    search: Option<String>,
    sort: Option<String>,
    order: Option<String>,
    filters: Option<String>,
) -> Result<crate::src_domain::SrcAcaoPage, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::list_acoes_filtered(
        &conn,
        limit,
        offset,
        search.as_deref(),
        sort.as_deref(),
        order.as_deref(),
        filters.as_deref(),
    )
}

#[tauri::command(async)]
pub fn src_get_acao(state: State<'_, AppState>, id: i64) -> Result<crate::crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::get_acao(&conn, id)
}

#[tauri::command(async)]
pub fn src_create_acao(
    state: State<'_, AppState>,
    payload: crate::crud::Record,
) -> Result<i64, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::create_acao(&conn, &payload)
}

#[tauri::command(async)]
pub fn src_update_acao(
    state: State<'_, AppState>,
    id: i64,
    payload: crate::crud::Record,
    reason: Option<String>,
) -> Result<(), AppError> {
    let session = state.require_session()?;
    let mut conn = state.db()?;
    crate::project_curation::apply_src_acao_edit_with_curation(
        &mut conn,
        id,
        &payload,
        reason.as_deref().unwrap_or(""),
        &session.username,
    )
}

#[tauri::command(async)]
pub fn src_delete_acao(
    state: State<'_, AppState>,
    id: i64,
    force: Option<bool>,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::delete_acao(&conn, id, force.unwrap_or(false))
}

#[tauri::command(async)]
pub fn src_list_participacoes(
    state: State<'_, AppState>,
    acao_id: i64,
) -> Result<Vec<crate::crud::Record>, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::list_participacoes(&conn, acao_id)
}

#[tauri::command(async)]
pub fn src_create_participacao(
    state: State<'_, AppState>,
    acao_id: i64,
    payload: crate::crud::Record,
) -> Result<i64, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::create_participacao(&conn, acao_id, &payload)
}

#[tauri::command(async)]
pub fn src_update_participacao(
    state: State<'_, AppState>,
    id: i64,
    payload: crate::crud::Record,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::update_participacao(&conn, id, &payload)
}

#[tauri::command(async)]
pub fn src_delete_participacao(
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::delete_participacao(&conn, id)
}

#[tauri::command(async)]
pub fn src_get_meta(state: State<'_, AppState>) -> Result<crate::crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::get_meta(&conn)
}

#[tauri::command(async)]
pub fn src_update_meta(
    state: State<'_, AppState>,
    campus: Option<String>,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::src_domain::update_meta(&conn, campus.as_deref())
}

// -------------------------------------------------------------- Egressos (035)

#[tauri::command(async)]
pub fn import_egressos_dir(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::egressos_domain::EgressosImportSummary>, AppError> {
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    state.require_session()?;

    let chosen = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => std::path::PathBuf::from(p),
        None => match app.dialog().file().blocking_pick_folder() {
            Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
            None => return Ok(None),
        },
    };

    let data_dir = app_data_dir(&app)?;
    let mut conn = state.etl_connection()?;
    let summary = crate::egressos_domain::import_dir(&mut conn, &chosen, &data_dir, |p| {
        let _ = app.emit("egressos-import://progress", p);
    })?;

    Ok(Some(summary))
}

#[tauri::command(async)]
pub fn export_egressos_dir(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::egressos_domain::EgressosExportSummary>, AppError> {
    use tauri_plugin_dialog::DialogExt;

    state.require_session()?;

    let target = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => std::path::PathBuf::from(p),
        None => match app.dialog().file().blocking_pick_folder() {
            Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
            None => return Ok(None),
        },
    };

    let conn = state.etl_connection()?;
    let summary = crate::egressos_domain::export_dir(&conn, &target)?;
    Ok(Some(summary))
}

#[tauri::command(async)]
pub fn egressos_get_catalog(
    state: State<'_, AppState>,
) -> Result<crate::egressos_domain::EgressosCatalogView, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::egressos_domain::get_catalog(&conn)
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn egressos_list_rows(
    state: State<'_, AppState>,
    file_key: String,
    section_key: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
    search: Option<String>,
    sort: Option<String>,
    order: Option<String>,
    filters: Option<String>,
) -> Result<crate::egressos_domain::EgressosRowPage, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::egressos_domain::list_rows_filtered(
        &conn,
        &file_key,
        section_key.as_deref(),
        limit,
        offset,
        search.as_deref(),
        sort.as_deref(),
        order.as_deref(),
        filters.as_deref(),
    )
}

#[tauri::command(async)]
pub fn egressos_get_row(
    state: State<'_, AppState>,
    id: i64,
) -> Result<crate::crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::egressos_domain::get_row(&conn, id)
}

#[tauri::command(async)]
pub fn egressos_create_row(
    state: State<'_, AppState>,
    file_key: String,
    section_key: Option<String>,
    payload: crate::crud::Record,
) -> Result<crate::crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::egressos_domain::create_row(&conn, &file_key, section_key.as_deref(), &payload)
}

#[tauri::command(async)]
pub fn egressos_update_row(
    state: State<'_, AppState>,
    id: i64,
    payload: crate::crud::Record,
    propagate: Option<bool>,
) -> Result<crate::egressos_domain::EgressosMutationResult, AppError> {
    state.require_session()?;
    let mut conn = state.db()?;
    crate::egressos_domain::update_row(&mut conn, id, &payload, propagate.unwrap_or(false))
}

#[tauri::command(async)]
pub fn egressos_delete_row(
    state: State<'_, AppState>,
    id: i64,
    propagate: Option<bool>,
) -> Result<crate::egressos_domain::EgressosDeleteResult, AppError> {
    state.require_session()?;
    let mut conn = state.db()?;
    crate::egressos_domain::delete_row(&mut conn, id, propagate.unwrap_or(false))
}

#[tauri::command(async)]
pub fn egressos_get_envelope(
    state: State<'_, AppState>,
    file_key: String,
) -> Result<crate::crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::egressos_domain::get_envelope(&conn, &file_key)
}

#[tauri::command(async)]
pub fn egressos_update_envelope(
    state: State<'_, AppState>,
    file_key: String,
    payload: crate::crud::Record,
) -> Result<crate::crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::egressos_domain::update_envelope(&conn, &file_key, &payload)
}

// ----------------------------------------------------------- special ops (020)

// ------------------------------------------------------- GitHub sync (034)
//
// Toda a conversa com github.com acontece no núcleo (Princípio VI); aqui só
// orquestramos: sessão, config local (sync_domain), cliente HTTP
// (sync_github) e os imports/exports já existentes — o ritual de segurança
// do import manual é o MESMO, só muda a origem dos bytes (FR-003).

#[tauri::command(async)]
pub fn github_get_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
) -> Result<crate::sync_domain::SyncConfigView, AppError> {
    state.require_session()?;
    let file = crate::sync_domain::load_config(&app_data_dir(&app)?)?;
    crate::sync_domain::config_view(&project, &file)
}

#[tauri::command(async)]
pub async fn github_download(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
    url: String,
) -> Result<serde_json::Value, AppError> {
    use tauri::Emitter;
    state.require_session()?;

    let data_dir = app_data_dir(&app)?;
    let config = crate::sync_domain::load_config(&data_dir)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        config.token,
    );
    let mut conn = state.etl_connection()?;

    let result = if project == "egressos" {
        let dir_source = crate::sync_domain::normalize_egressos_source(&url)?;
        crate::sync_github::download_egressos_dir(
            &mut conn,
            &data_dir,
            &dir_source,
            &client,
            &|p| {
                let _ = app.emit("sync://progress", p);
            },
        )
        .await
        .and_then(|summary| {
            serde_json::to_value(summary)
                .map_err(|e| AppError::Internal(format!("resumo ilegível: {e}")))
        })
    } else {
        let source = crate::sync_domain::normalize_url(&url)?;
        crate::sync_github::download_and_import(
            &mut conn,
            &data_dir,
            &project,
            &source,
            &client,
            &|p| {
                let _ = app.emit("sync://progress", p);
            },
        )
        .await
    };

    let _ = app.emit(
        "sync://progress",
        crate::sync_domain::SyncProgress {
            operation: "download",
            project: project.clone(),
            phase: if result.is_ok() { "done" } else { "failed" },
            bytes_done: 0,
            bytes_total: None,
        },
    );
    result
}

#[tauri::command(async)]
pub fn github_set_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
    repo: String,
    branch: String,
    path: String,
) -> Result<(), AppError> {
    state.require_session()?;
    crate::sync_domain::set_project_config(&app_data_dir(&app)?, &project, &repo, &branch, &path)?;
    Ok(())
}

#[tauri::command(async)]
pub async fn github_check_destination(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
) -> Result<crate::sync_domain::CheckDestinationView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let config = crate::sync_domain::load_config(&data_dir)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        config.token,
    );
    crate::sync_github::check_project_destination(&data_dir, &project, &client).await
}

#[tauri::command(async)]
pub async fn github_list_branches(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
    repo: Option<String>,
) -> Result<Vec<crate::sync_domain::RemoteBranchInfo>, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let config = crate::sync_domain::load_config(&data_dir)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        config.token,
    );
    crate::sync_github::list_project_branches(&data_dir, &project, repo.as_deref(), &client).await
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn github_upload(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: String,
    confirm_overwrite: Option<bool>,
    create_new_branch: Option<bool>,
    base_branch: Option<String>,
    new_branch: Option<String>,
    target_branch: Option<String>,
) -> Result<crate::sync_github::UploadResult, AppError> {
    use tauri::Emitter;
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let config = crate::sync_domain::load_config(&data_dir)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        config.token,
    );
    let branch_options = crate::sync_domain::UploadBranchOptions {
        create_new_branch: create_new_branch.unwrap_or(false),
        base_branch,
        new_branch,
        target_branch,
    };

    let result = if project == "egressos" {
        Err(crate::sync_domain::check_upload_allowed("egressos").unwrap_err())
    } else if project == "src" {
        let mut conn = state.etl_connection()?;
        crate::sync_github::upload_src_curation_with_options(
            &mut conn,
            &data_dir,
            confirm_overwrite.unwrap_or(false),
            &branch_options,
            &client,
            &|p| {
                let _ = app.emit("sync://progress", p);
            },
        )
        .await
    } else if project == "egressos_dados" {
        let mut conn = state.etl_connection()?;
        crate::sync_github::upload_egressos_dados_curation_with_options(
            &mut conn,
            &data_dir,
            confirm_overwrite.unwrap_or(false),
            &branch_options,
            &client,
            &|p| {
                let _ = app.emit("sync://progress", p);
            },
        )
        .await
    } else if project == "horizon_v2" {
        let mut conn = state.etl_connection()?;
        crate::sync_github::upload_horizon_v2_curation_with_options(
            &mut conn,
            &data_dir,
            confirm_overwrite.unwrap_or(false),
            &branch_options,
            &client,
            &|p| {
                let _ = app.emit("sync://progress", p);
            },
        )
        .await
    } else {
        let (canonical_bytes, parquet_bytes) = {
            let conn = state.etl_connection()?;
            let original = std::fs::read(data_dir.join(crate::import::ORIGINAL_ARCHIVE)).ok();
            let (b, _tables, _preserved) =
                crate::export::build_archive(&conn, original.as_deref(), |_| {})?;
            let pq = crate::parquet_export::build_parquet_archive(&b)?;
            (b, pq)
        };

        crate::sync_github::upload_horizon_dual_export_with_options(
            canonical_bytes,
            parquet_bytes,
            &data_dir,
            &project,
            confirm_overwrite.unwrap_or(false),
            &branch_options,
            &client,
            &|p| {
                let _ = app.emit("sync://progress", p);
            },
        )
        .await
    };

    let _ = app.emit(
        "sync://progress",
        crate::sync_domain::SyncProgress {
            operation: "upload",
            project: project.clone(),
            phase: if result.is_ok() { "done" } else { "failed" },
            bytes_done: 0,
            bytes_total: None,
        },
    );

    result
}

#[tauri::command(async)]
pub fn github_save_token(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<(), AppError> {
    state.require_session()?;
    let token = token.trim();
    if token.is_empty() {
        return Err(AppError::SyncConfig("Token de acesso não pode ficar vazio.".into()));
    }
    let data_dir = app_data_dir(&app)?;
    let mut file = crate::sync_domain::load_config(&data_dir)?;
    file.token = Some(token.to_string());
    crate::sync_domain::save_config(&data_dir, &file)?;
    Ok(())
}

#[tauri::command(async)]
pub async fn github_test_token(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::sync_github::TokenInfo, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let file = crate::sync_domain::load_config(&data_dir)?;
    let token = file.token.ok_or_else(|| {
        AppError::SyncConfig("Nenhum token configurado.".into())
    })?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        Some(token),
    );
    client.test_token().await
}

#[tauri::command(async)]
pub fn github_remove_token(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let mut file = crate::sync_domain::load_config(&data_dir)?;
    file.token = None;
    crate::sync_domain::save_config(&data_dir, &file)?;
    Ok(())
}

// ---------------------------------------------------- Gemini AI Token (SEP-042)

#[tauri::command(async)]
pub fn gemini_token_status(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::sync_domain::GeminiTokenStatusView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::gemini_token_status(&data_dir)
}

#[tauri::command(async)]
pub fn gemini_save_token(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    token: Option<String>,
    model: Option<String>,
) -> Result<crate::sync_domain::GeminiTokenStatusView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::save_gemini_token(
        &data_dir,
        token.as_deref().unwrap_or(""),
        model.as_deref(),
    )
}

#[tauri::command(async)]
pub async fn gemini_test_token(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::sync_domain::GeminiTokenTestResult, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let file = crate::sync_domain::load_config(&data_dir)?;
    let token = file
        .gemini_token
        .as_deref()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            AppError::SyncConfig("Nenhuma chave de API do Gemini configurada.".into())
        })?;
    let client = crate::ai_chatbot::GeminiClient::new(
        crate::ai_chatbot::GEMINI_API_BASE,
        token,
        file.gemini_model,
    );
    client.test_token().await
}

#[tauri::command(async)]
pub fn gemini_remove_token(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::remove_gemini_token(&data_dir)
}

// ---------------------------------------------------- Multi-Provider AI (SEP-043)

#[tauri::command(async)]
pub fn ai_providers_status(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::sync_domain::AiProvidersStateView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::ai_providers_status(&data_dir)
}

#[tauri::command(async)]
pub fn ai_provider_save(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
    api_key: Option<String>,
    model: Option<String>,
    base_url: Option<String>,
    custom_label: Option<String>,
    set_active: Option<bool>,
) -> Result<crate::sync_domain::AiProvidersStateView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::save_ai_provider(
        &data_dir,
        &provider_id,
        api_key.as_deref(),
        model.as_deref(),
        base_url.as_deref(),
        custom_label.as_deref(),
        set_active.unwrap_or(false),
    )
}

#[tauri::command(async)]
pub fn ai_provider_set_active(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
    model: Option<String>,
) -> Result<crate::sync_domain::AiProvidersStateView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::set_active_ai_provider(&data_dir, &provider_id, model.as_deref())
}

#[tauri::command(async)]
pub async fn ai_provider_test(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
    api_key: Option<String>,
    model: Option<String>,
    base_url: Option<String>,
) -> Result<crate::ai_providers::AiProviderTestResult, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    let mut cfg = crate::sync_domain::load_config(&data_dir)?;
    crate::sync_domain::normalize_ai_providers(&mut cfg);
    let saved = cfg.ai_providers.get(&provider_id);

    let effective_key = api_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| saved.and_then(|s| s.api_key.clone()));
    let effective_model = model
        .filter(|m| !m.trim().is_empty())
        .or_else(|| saved.and_then(|s| s.model.clone()));
    let effective_base = base_url
        .filter(|u| !u.trim().is_empty())
        .or_else(|| saved.and_then(|s| s.base_url.clone()));

    crate::ai_providers::test_provider_connection(
        &provider_id,
        effective_key,
        effective_model,
        effective_base,
    )
    .await
}

#[tauri::command(async)]
pub fn ai_provider_remove(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<crate::sync_domain::AiProvidersStateView, AppError> {
    state.require_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::remove_ai_provider(&data_dir, &provider_id)
}

// ---------------------------------------------------- AI Chatbot Assistant (SEP-042 / SEP-043)

#[tauri::command(async)]
pub fn ai_list_messages(
    state: State<'_, AppState>,
    scope: String,
) -> Result<Vec<crate::ai_chatbot::AiChatMessageRecord>, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::ai_chatbot::list_messages_by_scope(&conn, &scope)
}

#[tauri::command(async)]
pub async fn ai_send_message(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    payload: crate::ai_chatbot::AskAiChatbotInput,
) -> Result<Vec<crate::ai_chatbot::AiChatMessageRecord>, AppError> {
    state.require_session()?;
    crate::ai_chatbot::validate_scope(&payload.scope)?;
    let msg_text = payload.message.trim();
    if msg_text.is_empty() {
        return Err(AppError::Validation(
            "A mensagem não pode ficar vazia.".into(),
        ));
    }

    let data_dir = app_data_dir(&app)?;
    let active_secret = crate::sync_domain::resolve_active_ai_provider_secret(&data_dir)?;

    // 1. Fase SQLite inicial (insere pergunta e extrai contexto)
    let ctx = {
        let conn = state.db()?;
        crate::ai_chatbot::insert_message(
            &conn,
            &payload.scope,
            "user",
            msg_text,
            &[],
            None,
        )?;
        crate::ai_chatbot::build_workspace_context(&conn, &payload.scope, msg_text)?
    }; // Lock do SQLite liberado antes do await da rede!

    // 2. Chamada de rede ao provedor ativo global (Gemini mantém fallback de modelos)
    let (mut answer_markdown, raw_charts) = if active_secret.provider_id == "gemini" {
        let token = active_secret.api_key.as_deref().unwrap_or("");
        crate::ai_chatbot::call_gemini_api(
            &active_secret.base_url,
            token,
            &active_secret.model,
            &ctx,
            msg_text,
        )
        .await?
    } else {
        crate::ai_providers::call_active_provider_for_workspace(&active_secret, &ctx, msg_text)
            .await?
    };

    if payload.generate_image && !active_secret.supports_native_image {
        answer_markdown.push_str(&format!(
            "\n\n> **Nota (Modo Híbrido):** O provedor ativo (**{}**) não gera imagens ilustrativas nativas, mas seus gráficos e infográficos em **PNG de alta resolução** foram renderizados localmente com os dados exatos da base.",
            active_secret.name
        ));
    }

    // 3. Fase SQLite final (avalia gráficos contra base local e salva resposta)
    let history = {
        let conn = state.db()?;
        let (evaluated_charts, image_data_url) =
            crate::ai_chatbot::evaluate_charts_and_infographic(
                &conn,
                &payload.scope,
                &answer_markdown,
                raw_charts,
            );

        crate::ai_chatbot::insert_message(
            &conn,
            &payload.scope,
            "assistant",
            &answer_markdown,
            &evaluated_charts,
            image_data_url.as_deref(),
        )?;

        crate::ai_chatbot::list_messages_by_scope(&conn, &payload.scope)?
    };

    Ok(history)
}

#[tauri::command(async)]
pub fn ai_clear_messages(
    state: State<'_, AppState>,
    scope: String,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::ai_chatbot::clear_messages_by_scope(&conn, &scope)
}

// ---------------------------------------------------- 6ª Aba: IA Global & Cross-Tab (SEP-043)

#[tauri::command(async)]
pub fn ai_global_overview(
    state: State<'_, AppState>,
) -> Result<crate::ai_cross_tab::GlobalWorkspacesOverview, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::ai_cross_tab::get_global_workspaces_overview(&conn)
}

#[tauri::command(async)]
pub async fn ai_send_global_message(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    payload: crate::ai_cross_tab::AskGlobalAiInput,
) -> Result<Vec<crate::ai_chatbot::AiChatMessageRecord>, AppError> {
    state.require_session()?;
    let msg_text = payload.message.trim();
    if msg_text.is_empty() {
        return Err(AppError::Validation(
            "A mensagem não pode ficar vazia.".into(),
        ));
    }
    let scopes = crate::ai_cross_tab::normalize_selected_scopes(&payload.selected_scopes)?;
    let data_dir = app_data_dir(&app)?;
    let active_secret = crate::sync_domain::resolve_active_ai_provider_secret(&data_dir)?;

    // 1. Fase SQLite inicial: grava pergunta em scope = "global" e monta prompt consolidado sem PII
    let system_prompt = {
        let conn = state.db()?;
        crate::ai_chatbot::insert_message(&conn, "global", "user", msg_text, &[], None)?;
        crate::ai_cross_tab::build_global_system_prompt(&conn, &scopes)?
    };

    // 2. Chamada ao provedor ativo global fora do lock SQLite
    let raw_reply =
        crate::ai_providers::call_provider_raw_text(&active_secret, &system_prompt, msg_text)
            .await?;
    let (mut answer_markdown, proposals) = crate::ai_chatbot::parse_structured_ai_response(&raw_reply);

    if payload.generate_image && !active_secret.supports_native_image {
        answer_markdown.push_str(&format!(
            "\n\n> **Nota (Modo Híbrido):** O provedor ativo (**{}**) gera gráficos e infográficos comparativos em **PNG de alta resolução** localmente com os dados exatos das abas selecionadas.",
            active_secret.name
        ));
    }

    // 3. Fase SQLite final: avalia gráficos cruzados ou individuais sobre os dados locais
    let history = {
        let conn = state.db()?;
        let mut evaluated: Vec<crate::ai_chatbot::GeneratedChartPayload> = Vec::new();
        for prop in proposals {
            let title = if prop.title.trim().is_empty() {
                "Comparativo Multi-Aba".to_string()
            } else {
                prop.title.clone()
            };
            let prop_scopes = if prop.source_scopes.is_empty() {
                scopes.clone()
            } else {
                prop.source_scopes
                    .iter()
                    .filter(|s| crate::ai_cross_tab::DATA_TAB_SCOPES.contains(&s.as_str()))
                    .cloned()
                    .collect()
            };
            let effective_scopes = if prop_scopes.is_empty() {
                scopes.clone()
            } else {
                prop_scopes
            };

            if let Some(dim) = prop
                .cross_dimension
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if let Ok(cross_chart) = crate::ai_cross_tab::evaluate_cross_tab_chart(
                    &conn,
                    &title,
                    prop.subtitle.clone(),
                    dim,
                    &effective_scopes,
                ) {
                    if !cross_chart.items.is_empty() || !cross_chart.series.is_empty() {
                        evaluated.push(cross_chart);
                        continue;
                    }
                }
            }

            // Fallback: gráfico proposto com itens explícitos ou comparativo de totais das abas
            let mut items: Vec<crate::analytics::ChartItem> =
                prop.items.iter().map(|i| i.to_chart_item()).collect();
            let sum: usize = items.iter().map(|i| i.count).sum();
            if sum > 0 {
                for it in &mut items {
                    if it.percentage == 0.0 {
                        it.percentage = ((it.count as f64 / sum as f64) * 1000.0).round() / 10.0;
                    }
                }
            }
            if !items.is_empty() {
                let img = Some(crate::ai_chatbot::generate_svg_infographic(
                    &title,
                    prop.subtitle.as_deref().or(Some("Análise Global")),
                    &items,
                    &prop.kind,
                ));
                evaluated.push(crate::ai_chatbot::GeneratedChartPayload {
                    title,
                    subtitle: prop.subtitle,
                    kind: if prop.kind.is_empty() { "bar".into() } else { prop.kind },
                    entity: if prop.entity.is_empty() { "global".into() } else { prop.entity },
                    group_by: prop.group_by,
                    metric: prop.metric,
                    metric_field: prop.metric_field,
                    filter_spec: crate::analytics::FilterSpec::default(),
                    items,
                    image_data_url: img,
                    source_scopes: effective_scopes,
                    cross_dimension: prop.cross_dimension,
                    categories: Vec::new(),
                    series: Vec::new(),
                });
            }
        }

        // Se o usuário pediu explicitamente gráfico/imagem/comparação e nenhum gráfico veio preenchido, gera resumo comparativo real das abas selecionadas
        let q_low = msg_text.to_lowercase();
        let asked_visual = payload.generate_image
            || q_low.contains("gráfico")
            || q_low.contains("grafico")
            || q_low.contains("imagem")
            || q_low.contains("compar");
        if evaluated.is_empty() && asked_visual {
            let dim = if q_low.contains("campus") || q_low.contains("campi") {
                "campus"
            } else if q_low.contains("ano") {
                "ano"
            } else if q_low.contains("curso") {
                "curso"
            } else {
                "resumo_abas"
            };
            if let Ok(fallback_chart) = crate::ai_cross_tab::evaluate_cross_tab_chart(
                &conn,
                "Comparativo Multi-Aba",
                Some("Dados consolidados das abas selecionadas".into()),
                dim,
                &scopes,
            ) {
                if !fallback_chart.items.is_empty() || !fallback_chart.series.is_empty() {
                    evaluated.push(fallback_chart);
                }
            }
        }

        let image_data_url = evaluated
            .first()
            .and_then(|c| c.image_data_url.clone());

        crate::ai_chatbot::insert_message(
            &conn,
            "global",
            "assistant",
            &answer_markdown,
            &evaluated,
            image_data_url.as_deref(),
        )?;

        crate::ai_chatbot::list_messages_by_scope(&conn, "global")?
    };

    Ok(history)
}

#[tauri::command(async)]
pub fn ai_list_global_pinned_charts(
    state: State<'_, AppState>,
) -> Result<Vec<crate::ai_cross_tab::GlobalPinnedChartRecord>, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::ai_cross_tab::list_global_pinned_charts(&conn)
}

#[tauri::command(async)]
pub fn ai_pin_global_chart(
    state: State<'_, AppState>,
    payload: crate::ai_cross_tab::PinGlobalChartInput,
) -> Result<crate::ai_cross_tab::GlobalPinnedChartRecord, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::ai_cross_tab::pin_global_chart(&conn, &payload)
}

#[tauri::command(async)]
pub fn ai_delete_global_pinned_chart(
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::ai_cross_tab::delete_global_pinned_chart(&conn, id)
}

// ------------------------------------------- Egressos-Dados Org Auth (SEP-036)

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct EgressosDadosWorkspaceView {
    pub organization: String,
    pub login: String,
    pub token_hint: String,
    pub tables_ready: bool,
}

#[tauri::command(async)]
pub async fn egressos_dados_login(
    state: State<'_, AppState>,
    token: String,
) -> Result<crate::state::EgressosDadosAuthStatus, AppError> {
    state.require_session()?;
    let token = token.trim().to_string();
    if token.is_empty() {
        let _ = state.close_egressos_dados_session();
        return Err(AppError::Validation(
            "Informe o Token de Acesso Pessoal do GitHub.".into(),
        ));
    }

    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        Some(token.clone()),
    );
    match client
        .verify_org_membership(crate::state::REQUIRED_EGRESSOS_DADOS_ORG)
        .await
    {
        Ok(info) => state.open_egressos_dados_session(&info.login, &info.organization, &token),
        Err(err) => {
            let _ = state.close_egressos_dados_session();
            Err(err)
        }
    }
}

#[tauri::command(async)]
pub fn egressos_dados_status(
    state: State<'_, AppState>,
) -> Result<crate::state::EgressosDadosAuthStatus, AppError> {
    state.current_egressos_dados_status()
}

#[tauri::command(async)]
pub fn egressos_dados_logout(
    state: State<'_, AppState>,
) -> Result<crate::state::EgressosDadosAuthStatus, AppError> {
    state.require_session()?;
    state.close_egressos_dados_session()
}

#[tauri::command(async)]
pub fn egressos_dados_get_workspace(
    state: State<'_, AppState>,
) -> Result<EgressosDadosWorkspaceView, AppError> {
    let auth = state.require_egressos_dados_session()?;
    Ok(EgressosDadosWorkspaceView {
        organization: auth.organization,
        login: auth.login,
        token_hint: auth.token_hint,
        tables_ready: true,
    })
}

// ------------------------------------------- Egressos-Dados Tables & Sync (SEP-037)

#[tauri::command(async)]
pub fn egressos_dados_get_catalog(
    state: State<'_, AppState>,
) -> Result<crate::egressos_dados_domain::EgressosDadosCatalogView, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::egressos_dados_domain::get_catalog(&conn)
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn egressos_dados_list_rows(
    state: State<'_, AppState>,
    file_key: String,
    section_key: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
    search: Option<String>,
    sort: Option<String>,
    order: Option<String>,
    filters: Option<String>,
) -> Result<crate::egressos_dados_domain::EgressosDadosRowPage, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::egressos_dados_domain::list_rows_filtered(
        &conn,
        &file_key,
        section_key.as_deref(),
        limit,
        offset,
        search.as_deref(),
        sort.as_deref(),
        order.as_deref(),
        filters.as_deref(),
    )
}

#[tauri::command(async)]
pub fn egressos_dados_get_row(
    state: State<'_, AppState>,
    id: i64,
) -> Result<crate::crud::Record, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::egressos_dados_domain::get_row(&conn, id)
}

#[tauri::command(async)]
pub fn egressos_dados_create_row(
    state: State<'_, AppState>,
    file_key: String,
    section_key: Option<String>,
    payload: crate::crud::Record,
) -> Result<crate::crud::Record, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::egressos_dados_domain::create_row(&conn, &file_key, section_key.as_deref(), &payload)
}

#[tauri::command(async)]
pub fn egressos_dados_update_row(
    state: State<'_, AppState>,
    id: i64,
    payload: crate::crud::Record,
    propagate: Option<bool>,
    reason: Option<String>,
) -> Result<crate::egressos_dados_domain::EgressosDadosMutationResult, AppError> {
    let session = state.require_egressos_dados_session()?;
    let mut conn = state.db()?;
    crate::project_curation::apply_egressos_dados_edit_with_curation(
        &mut conn,
        id,
        &payload,
        propagate.unwrap_or(false),
        reason.as_deref().unwrap_or(""),
        &session.login,
    )
}

#[tauri::command(async)]
pub fn egressos_dados_delete_row(
    state: State<'_, AppState>,
    id: i64,
    propagate: Option<bool>,
) -> Result<crate::egressos_dados_domain::EgressosDadosDeleteResult, AppError> {
    state.require_egressos_dados_session()?;
    let mut conn = state.db()?;
    crate::egressos_dados_domain::delete_row(&mut conn, id, propagate.unwrap_or(false))
}

#[tauri::command(async)]
pub fn egressos_dados_get_envelope(
    state: State<'_, AppState>,
    file_key: String,
) -> Result<crate::crud::Record, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::egressos_dados_domain::get_envelope(&conn, &file_key)
}

#[tauri::command(async)]
pub fn egressos_dados_update_envelope(
    state: State<'_, AppState>,
    file_key: String,
    payload: crate::crud::Record,
) -> Result<crate::crud::Record, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::egressos_dados_domain::update_envelope(&conn, &file_key, &payload)
}

#[tauri::command(async)]
pub fn egressos_dados_import_dir(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::egressos_dados_domain::EgressosDadosImportSummary>, AppError> {
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    state.require_egressos_dados_session()?;

    let chosen = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => std::path::PathBuf::from(p),
        None => match app.dialog().file().blocking_pick_folder() {
            Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
            None => return Ok(None),
        },
    };

    let data_dir = app_data_dir(&app)?;
    let mut conn = state.etl_connection()?;
    let summary =
        crate::egressos_dados_domain::import_dir(&mut conn, &chosen, &data_dir, |p| {
            let _ = app.emit("egressos-dados-import://progress", p);
        })?;

    Ok(Some(summary))
}

#[tauri::command(async)]
pub fn egressos_dados_export_dir(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> Result<Option<crate::egressos_dados_domain::EgressosDadosExportSummary>, AppError> {
    use tauri_plugin_dialog::DialogExt;

    state.require_egressos_dados_session()?;

    let target = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => std::path::PathBuf::from(p),
        None => match app.dialog().file().blocking_pick_folder() {
            Some(f) => f.into_path().map_err(|e| AppError::Internal(e.to_string()))?,
            None => return Ok(None),
        },
    };

    let conn = state.etl_connection()?;
    let summary = crate::egressos_dados_domain::export_dir(&conn, &target)?;
    Ok(Some(summary))
}

#[tauri::command(async)]
pub fn egressos_dados_list_snapshots(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<crate::egressos_dados_domain::EgressosDadosSnapshotInfo>, AppError> {
    state.require_egressos_dados_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::egressos_dados_domain::list_snapshots(&data_dir)
}

#[tauri::command(async)]
pub fn egressos_dados_sync_get_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::sync_domain::SyncConfigView, AppError> {
    let auth = state.require_egressos_dados_session()?;
    let file = crate::sync_domain::load_config(&app_data_dir(&app)?)?;
    let mut view = crate::sync_domain::config_view("egressos_dados", &file)?;
    view.has_token = true;
    view.token_hint = Some(auth.token_hint);
    Ok(view)
}

#[tauri::command(async)]
pub fn egressos_dados_sync_set_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    repo: String,
    branch: String,
    path: String,
) -> Result<crate::sync_domain::SyncConfigView, AppError> {
    let auth = state.require_egressos_dados_session()?;
    let data_dir = app_data_dir(&app)?;
    crate::sync_domain::set_project_config(
        &data_dir,
        "egressos_dados",
        &repo,
        &branch,
        &path,
    )?;
    let file = crate::sync_domain::load_config(&data_dir)?;
    let mut view = crate::sync_domain::config_view("egressos_dados", &file)?;
    view.has_token = true;
    view.token_hint = Some(auth.token_hint);
    Ok(view)
}

#[tauri::command(async)]
pub async fn egressos_dados_sync_download(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    source_url: Option<String>,
    repo: Option<String>,
    branch: Option<String>,
    path: Option<String>,
) -> Result<crate::egressos_dados_domain::EgressosDadosImportSummary, AppError> {
    use tauri::Emitter;
    let auth = state.require_egressos_dados_session()?;
    let data_dir = app_data_dir(&app)?;
    let file = crate::sync_domain::load_config(&data_dir)?;
    let cfg = crate::sync_domain::effective_project_config("egressos_dados", &file);

    let dir_source = if let Some(url) = source_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        crate::sync_domain::normalize_egressos_dados_source(url)?
    } else {
        let effective_repo = repo
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&cfg.repo);
        let effective_branch = branch
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&cfg.branch);
        let effective_path = path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&cfg.path);
        let (owner, repo_name) = effective_repo
            .split_once('/')
            .ok_or_else(|| AppError::SyncConfig("Repositório deve estar no formato 'owner/name'.".into()))?;
        crate::sync_domain::EgressosDirSource {
            owner: owner.to_string(),
            repo: repo_name.to_string(),
            reference: effective_branch.to_string(),
            dir: effective_path.to_string(),
        }
    };

    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        Some(auth.token),
    );
    let mut conn = state.etl_connection()?;

    let result = crate::sync_github::download_egressos_dados_repo(
        &mut conn,
        &data_dir,
        &dir_source,
        &client,
        &|p| {
            let _ = app.emit("sync://progress", p);
        },
    )
    .await;

    let _ = app.emit(
        "sync://progress",
        crate::sync_domain::SyncProgress {
            operation: "download",
            project: "egressos_dados".into(),
            phase: if result.is_ok() { "done" } else { "failed" },
            bytes_done: 0,
            bytes_total: None,
        },
    );

    result
}

#[tauri::command(async)]
pub async fn egressos_dados_sync_list_branches(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    repo: Option<String>,
) -> Result<Vec<crate::sync_domain::RemoteBranchInfo>, AppError> {
    let auth = state.require_egressos_dados_session()?;
    let data_dir = app_data_dir(&app)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        Some(auth.token),
    );
    crate::sync_github::list_project_branches(
        &data_dir,
        "egressos_dados",
        repo.as_deref(),
        &client,
    )
    .await
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn egressos_dados_sync_upload(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    confirm_overwrite: Option<bool>,
    commit_message: Option<String>,
    create_new_branch: Option<bool>,
    base_branch: Option<String>,
    new_branch: Option<String>,
    target_branch: Option<String>,
) -> Result<crate::sync_github::UploadResult, AppError> {
    use tauri::Emitter;
    let auth = state.require_egressos_dados_session()?;
    let data_dir = app_data_dir(&app)?;
    let client = crate::sync_github::GitHubClient::new(
        crate::sync_github::GITHUB_API,
        Some(auth.token),
    );
    let mut conn = state.etl_connection()?;
    let branch_options = crate::sync_domain::UploadBranchOptions {
        create_new_branch: create_new_branch.unwrap_or(false),
        base_branch,
        new_branch,
        target_branch,
    };

    let result = crate::sync_github::upload_egressos_dados_repo_with_options(
        &mut conn,
        &data_dir,
        confirm_overwrite.unwrap_or(true),
        commit_message.as_deref(),
        &branch_options,
        &client,
        &|p| {
            let _ = app.emit("sync://progress", p);
        },
    )
    .await;

    let _ = app.emit(
        "sync://progress",
        crate::sync_domain::SyncProgress {
            operation: "upload",
            project: "egressos_dados".into(),
            phase: if result.is_ok() { "done" } else { "failed" },
            bytes_done: 0,
            bytes_total: None,
        },
    );

    result
}


// ----------------------------------------------------------- special ops (020)

#[tauri::command(async)]
pub fn merge_entities(
    state: State<'_, AppState>,
    entity: String,
    source_ids: Vec<i64>,
    resolved_data: crud::Record,
) -> Result<crud::Record, AppError> {
    state.require_session()?;
    let mut conn = state.etl_connection()?;
    crate::special::merge(&mut conn, &entity, &source_ids, &resolved_data)
}

#[tauri::command(async)]
pub fn link_entities(
    state: State<'_, AppState>,
    parent_type: String,
    parent_id: i64,
    child_type: String,
    child_id: i64,
) -> Result<crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::special::link(&conn, &parent_type, parent_id, &child_type, child_id)
}

#[tauri::command(async)]
pub fn hv2_merge_entities(
    state: State<'_, AppState>,
    entity: String,
    source_ids: Vec<i64>,
    resolved_data: crud::Record,
    reason: Option<String>,
) -> Result<crud::Record, AppError> {
    let session = state.require_session()?;
    let mut conn = state.etl_connection()?;
    crate::curation_domain::apply_merge_with_curation(
        &mut conn,
        &entity,
        &source_ids,
        &resolved_data,
        reason.as_deref().unwrap_or(""),
        &session.username,
    )
}

#[tauri::command(async)]
pub fn hv2_link_entities(
    state: State<'_, AppState>,
    parent_type: String,
    parent_id: i64,
    child_type: String,
    child_id: i64,
) -> Result<crud::Record, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::special::hv2_link(&conn, &parent_type, parent_id, &child_type, child_id)
}

#[tauri::command(async)]
pub fn logout(state: State<'_, AppState>) -> Result<(), AppError> {
    state.close_session()
}

#[derive(serde::Serialize)]
pub struct SessionStatus {
    pub authenticated: bool,
    pub username: Option<String>,
}

#[tauri::command(async)]
pub fn session_status(state: State<'_, AppState>) -> Result<SessionStatus, AppError> {
    let s = state.current_session()?;
    Ok(SessionStatus {
        authenticated: s.is_some(),
        username: s.map(|s| s.username),
    })
}

// --------------------------------------------------- SEP-040: Analytics & Status

#[tauri::command(async)]
pub fn projects_status(
    state: State<'_, AppState>,
) -> Result<Vec<crate::analytics::ProjectWorkspaceStatus>, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::analytics::compute_projects_status(&conn)
}

#[tauri::command(async)]
pub fn hv2_get_analytics(
    state: State<'_, AppState>,
    entity: Option<String>,
    filters: Option<String>,
) -> Result<crate::analytics::DashboardPayload, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::analytics::horizon_analytics_filtered(&conn, true, entity.as_deref(), filters.as_deref())
}

#[tauri::command(async)]
pub fn get_horizon_analytics(
    state: State<'_, AppState>,
    entity: Option<String>,
    filters: Option<String>,
) -> Result<crate::analytics::DashboardPayload, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::analytics::horizon_analytics_filtered(&conn, false, entity.as_deref(), filters.as_deref())
}

#[tauri::command(async)]
pub fn src_get_analytics(
    state: State<'_, AppState>,
    filters: Option<String>,
) -> Result<crate::analytics::DashboardPayload, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::analytics::src_analytics_filtered(&conn, filters.as_deref())
}

#[tauri::command(async)]
pub fn egressos_get_analytics(
    state: State<'_, AppState>,
    file_key: Option<String>,
    filters: Option<String>,
) -> Result<crate::analytics::DashboardPayload, AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::analytics::egressos_analytics_filtered(&conn, file_key.as_deref(), filters.as_deref())
}

#[tauri::command(async)]
pub fn egressos_dados_get_analytics(
    state: State<'_, AppState>,
    file_key: Option<String>,
    filters: Option<String>,
) -> Result<crate::analytics::DashboardPayload, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::analytics::egressos_dados_analytics_filtered(&conn, file_key.as_deref(), filters.as_deref())
}

// --------------------------------------------------- SEP-041: Custom Charts

#[tauri::command(async)]
pub fn create_custom_chart(
    state: State<'_, AppState>,
    payload: crate::analytics::NewCustomChartInput,
) -> Result<crate::analytics::CustomDashboardChart, AppError> {
    if payload.scope.trim() == "egressos-dados" {
        state.require_egressos_dados_session()?;
    } else {
        state.require_session()?;
    }
    let conn = state.db()?;
    crate::analytics::create_custom_chart(&conn, &payload)
}

#[tauri::command(async)]
pub fn list_custom_charts(
    state: State<'_, AppState>,
    scope: String,
    entity: Option<String>,
) -> Result<Vec<crate::analytics::CustomDashboardChart>, AppError> {
    if scope.trim() == "egressos-dados" {
        state.require_egressos_dados_session()?;
    } else {
        state.require_session()?;
    }
    let conn = state.db()?;
    crate::analytics::list_custom_charts(&conn, &scope, entity.as_deref())
}

#[tauri::command(async)]
pub fn delete_custom_chart(
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), AppError> {
    state.require_session()?;
    let conn = state.db()?;
    crate::analytics::delete_custom_chart(&conn, id)
}

// ------------------------------------------- SEP-043: Bolsistas × Cota × Sexo

/// Pastas onde as listagens costumam ficar (R15): ignoradas pelo git.
fn listagens_pastas_candidatas() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        v.push(cwd.join("dados-locais").join("listagens"));
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        v.push(std::path::PathBuf::from(home).join("dados-locais").join("listagens"));
    }
    v
}

pub(crate) fn listagens_cota_status_core(
    state: &AppState,
) -> Result<crate::listagens_cota::ListagensStatusView, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::listagens_cota::status(&conn, &listagens_pastas_candidatas())
}

#[tauri::command(async)]
pub fn listagens_cota_status(
    state: State<'_, AppState>,
) -> Result<crate::listagens_cota::ListagensStatusView, AppError> {
    state.require_egressos_dados_session()?;
    listagens_cota_status_core(&state)
}

/// Corpo testável da importação: o diálogo nativo e o emissor de eventos entram
/// por parâmetro. O gate vem antes de qualquer diálogo ou leitura (FR-022).
pub(crate) fn listagens_import_core(
    state: &AppState,
    paths: Option<Vec<String>>,
    selecao: Option<String>,
    escolher: impl FnOnce(bool, Option<std::path::PathBuf>) -> Result<Option<Vec<std::path::PathBuf>>, AppError>,
    emitir: impl FnMut(crate::listagens_cota::Progresso),
) -> Result<Option<crate::listagens_cota::ListagensImportSummary>, AppError> {
    state.require_egressos_dados_session()?;

    let mut caminhos: Vec<std::path::PathBuf> = paths
        .unwrap_or_default()
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
        .collect();
    if caminhos.is_empty() {
        let arquivos = selecao.as_deref() == Some("arquivos");
        let inicio = if arquivos {
            None
        } else {
            listagens_pastas_candidatas().into_iter().find(|p| p.is_dir())
        };
        match escolher(arquivos, inicio)? {
            Some(c) => caminhos = c,
            None => return Ok(None),
        }
    }
    let conn = state.etl_connection()?;
    Ok(Some(crate::listagens_cota::importar(&conn, &caminhos, emitir)?))
}

#[tauri::command(async)]
pub fn listagens_cota_import(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    paths: Option<Vec<String>>,
    selecao: Option<String>,
) -> Result<Option<crate::listagens_cota::ListagensImportSummary>, AppError> {
    state.require_egressos_dados_session()?;
    use tauri::Emitter;
    use tauri_plugin_dialog::DialogExt;

    let escolher = |arquivos: bool, inicio: Option<std::path::PathBuf>| {
        let mut dialogo = app.dialog().file();
        let convert = |f: tauri_plugin_dialog::FilePath| {
            f.into_path().map_err(|e| AppError::Internal(e.to_string()))
        };
        if arquivos {
            match dialogo.add_filter("Planilhas Excel", &["xlsx"]).blocking_pick_files() {
                Some(fs) => fs.into_iter().map(convert).collect::<Result<Vec<_>, _>>().map(Some),
                None => Ok(None),
            }
        } else {
            if let Some(p) = inicio {
                dialogo = dialogo.set_directory(p);
            }
            match dialogo.blocking_pick_folder() {
                Some(f) => Ok(Some(vec![convert(f)?])),
                None => Ok(None),
            }
        }
    };
    listagens_import_core(&state, paths, selecao, escolher, |p| {
        let _ = app.emit("listagens-cota-import://progress", p);
    })
}


/// Visão agregada Bolsistas × Cota × Sexo. `hoje` entra por parâmetro para o
/// domínio ser determinístico; o gate vem antes de qualquer acesso (FR-022).
pub(crate) fn listagens_get_view_core(
    state: &AppState,
    filtro: Option<String>,
    limiar: Option<u32>,
    hoje: crate::listagens_cota::Data,
) -> Result<crate::listagens_cota::agregacao::CotaSexoView, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::listagens_cota::agregacao::montar_view(
        &conn,
        filtro.as_deref().unwrap_or("todas"),
        crate::listagens_cota::limiar_efetivo(limiar),
        hoje,
    )
}

#[tauri::command(async)]
pub fn listagens_cota_get_view(
    state: State<'_, AppState>,
    filtro: Option<String>,
    limiar: Option<u32>,
) -> Result<crate::listagens_cota::agregacao::CotaSexoView, AppError> {
    state.require_egressos_dados_session()?;
    listagens_get_view_core(&state, filtro, limiar, crate::listagens_cota::Data::hoje())
}

pub(crate) fn listagens_review_core(
    state: &AppState,
    filtro: Option<String>,
    situacao: Option<String>,
    hoje: crate::listagens_cota::Data,
) -> Result<Vec<crate::listagens_cota::RevisaoItem>, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::listagens_cota::listar_revisao(
        &conn,
        filtro.as_deref().unwrap_or("todas"),
        situacao.as_deref(),
        hoje,
    )
}

#[tauri::command(async)]
pub fn listagens_cota_list_review(
    state: State<'_, AppState>,
    filtro: Option<String>,
    situacao: Option<String>,
) -> Result<Vec<crate::listagens_cota::RevisaoItem>, AppError> {
    state.require_egressos_dados_session()?;
    listagens_review_core(&state, filtro, situacao, crate::listagens_cota::Data::hoje())
}

/// Apaga os dados importados (FR-025). Gate antes de qualquer acesso.
pub(crate) fn listagens_clear_core(
    state: &AppState,
) -> Result<crate::listagens_cota::ListagensClearSummary, AppError> {
    state.require_egressos_dados_session()?;
    let conn = state.db()?;
    crate::listagens_cota::limpar(&conn)
}

#[tauri::command(async)]
pub fn listagens_cota_clear(
    state: State<'_, AppState>,
) -> Result<crate::listagens_cota::ListagensClearSummary, AppError> {
    state.require_egressos_dados_session()?;
    listagens_clear_core(&state)
}

#[cfg(test)]
mod tests {
    // ------------------------------------------------ SEP-043: listagens

    mod listagens {
        use crate::db;
        use crate::error::AppError;
        use crate::state::AppState;
        use std::path::PathBuf;
        use tauri::Manager;

        fn app_com(state: AppState) -> tauri::App<tauri::test::MockRuntime> {
            tauri::test::mock_builder()
                .manage(state)
                .build(tauri::generate_context!())
                .expect("app de teste")
        }

        /// Estado com banco em arquivo (a importação abre a própria conexão).
        fn estado_em_disco(dir: &std::path::Path) -> AppState {
            let conn = db::initialize(dir).unwrap();
            AppState::new(conn, dir.join("hub.db"))
        }

        fn com_sessao(state: &AppState) {
            state.open_session("admin@admin.com").unwrap();
            state
                .open_egressos_dados_session("fulano", "ifesserra-lab", "ghp_token_1234")
                .unwrap();
        }

        /// O gate é a PRIMEIRA instrução do corpo do comando (FR-022).
        fn gate_na_primeira_linha(nome: &str) {
            let source = include_str!("commands.rs");
            let source = &source[..source.find("#[cfg(test)]\nmod tests").unwrap()];
            let assinatura = format!("pub fn {nome}(");
            let inicio = source
                .find(&assinatura)
                .unwrap_or_else(|| panic!("comando {nome} inexistente"));
            let resto = &source[inicio..];
            let corpo = &resto[resto.find(") -> ").unwrap()..];
            let corpo = &corpo[corpo.find("{\n").unwrap() + 2..];
            let primeira = corpo.lines().find(|l| !l.trim().is_empty()).unwrap().trim();
            assert_eq!(
                primeira, "state.require_egressos_dados_session()?;",
                "{nome}: o gate deve ser a 1ª linha"
            );
        }

        #[test]
        fn listagens_status_e_import_tem_gate_na_primeira_linha() {
            gate_na_primeira_linha("listagens_cota_status");
            gate_na_primeira_linha("listagens_cota_import");
            gate_na_primeira_linha("listagens_cota_get_view");
            gate_na_primeira_linha("listagens_cota_list_review");
            gate_na_primeira_linha("listagens_cota_clear");
        }

        fn inserir_cenario_de_visao(state: &AppState) {
            let conn = state.db().unwrap();
            let pessoa = |id: i64, nome: &str, mats: &[(&str, i64, &str, &str, Option<&str>)]| {
                conn.execute(
                    "INSERT INTO lc_pessoas (id, chave, nome_normalizado) VALUES (?1, ?2, ?3)",
                    rusqlite::params![id, format!("P{id:06}"), nome],
                )
                .unwrap();
                for (m, per, sexo, forma, cota) in mats {
                    conn.execute(
                        "INSERT INTO lc_matriculas (matricula, pessoa_id, curso, situacao, sexo, \
                         forma_ingresso, cota, periodo_mais_recente) VALUES (?1, ?2, 'C', 'S', ?3, ?4, ?5, ?6)",
                        rusqlite::params![m, id, sexo, forma, cota, per],
                    )
                    .unwrap();
                    conn.execute(
                        "INSERT INTO lc_matricula_periodos (matricula, periodo) VALUES (?1, ?2)",
                        rusqlite::params![m, per],
                    )
                    .unwrap();
                }
            };
            // 2025/1 = 4050, 2026/1 = 4052
            pessoa(
                1,
                "ana teste",
                &[
                    ("MA", 4050, "F", "Ampla Concorrência", Some("Não possui")),
                    ("MB", 4052, "F", "SISU - Deficiência e escola pública", Some("Candidato com deficiência")),
                ],
            );
            let item = serde_json::json!([{
                "id": 1, "person_id": 1, "person_name": "Ana Teste", "status": "Ativa",
                "start_date": "2025-01-01 00:00:00.000000", "end_date": null,
                "fellowship": {"name": "B", "value": 400.0, "sponsor_name": "Fapes"}
            }]);
            conn.execute(
                "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
                [item.to_string()],
            )
            .unwrap();
        }

        #[test]
        fn listagens_get_view_sem_sessao_e_recusado_antes_de_ler() {
            let state = AppState::new(db::open_in_memory().unwrap(), PathBuf::from(":memory:"));
            let hoje = crate::listagens_cota::Data::novo(2026, 3, 1).unwrap();
            let r = super::super::listagens_get_view_core(&state, None, None, hoje);
            assert!(matches!(r, Err(AppError::Unauthenticated)));
            state.open_session("admin@admin.com").unwrap();
            let r = super::super::listagens_get_view_core(&state, Some("invalido".into()), None, hoje);
            assert!(
                matches!(r, Err(AppError::OrgUnauthorized(_))),
                "gate antes da validação do filtro"
            );
        }

        #[test]
        fn listagens_get_view_filtro_padrao_limiar_e_hoje() {
            let state = AppState::new(db::open_in_memory().unwrap(), PathBuf::from(":memory:"));
            com_sessao(&state);
            inserir_cenario_de_visao(&state);
            let data = |a, m, d| crate::listagens_cota::Data::novo(a, m, d).unwrap();

            let v = super::super::listagens_get_view_core(&state, None, None, data(2026, 3, 1)).unwrap();
            assert_eq!(v.filtro, "todas");
            assert_eq!(v.limiar, 5);
            // 1 pessoa: abaixo do limiar, a visão é suprimida por inteiro (SEP-043 US4);
            // a escolha da matrícula por `hoje` é coberta em `cruzamento`.
            assert_eq!(v.estado, "dados_insuficientes");
            assert_eq!(v.cobertura.vinculados, 1);

            // hoje em 2025/1: só a matrícula de 2025/1 é contemporânea (não cotista)
            let v = super::super::listagens_get_view_core(&state, Some("todas".into()), Some(2), data(2025, 6, 1)).unwrap();
            assert_eq!(v.limiar, 5, "limiar efetivo nunca abaixo de 5");
            assert_eq!(v.cobertura.vinculados, 1);

            let v = super::super::listagens_get_view_core(&state, Some("voluntaria".into()), Some(9), data(2026, 3, 1)).unwrap();
            assert_eq!(v.filtro, "voluntaria");
            assert_eq!(v.limiar, 9);
            assert_eq!(v.cobertura.total_bolsistas, 0);

            let r = super::super::listagens_get_view_core(&state, Some("outro".into()), None, data(2026, 3, 1));
            assert!(matches!(r, Err(AppError::Validation(_))));
        }

        #[test]
        fn listagens_status_sem_sessao_e_recusado() {
            let app = app_com(AppState::new(db::open_in_memory().unwrap(), PathBuf::from(":memory:")));
            let st = app.state::<AppState>();
            assert!(matches!(
                super::super::listagens_cota_status(st.clone()),
                Err(AppError::Unauthenticated)
            ));
            st.open_session("admin@admin.com").unwrap();
            assert!(matches!(
                super::super::listagens_cota_status(st.clone()),
                Err(AppError::OrgUnauthorized(_))
            ));
            st.open_egressos_dados_session("fulano", "ifesserra-lab", "ghp_token_1234").unwrap();
            let v = super::super::listagens_cota_status(st).unwrap();
            assert!(!v.carregado);
        }

        #[test]
        fn listagens_import_gate_antes_de_dialogo_e_leitura() {
            let dir = tempfile::tempdir().unwrap();
            let state = estado_em_disco(dir.path());
            let chamou = std::cell::Cell::new(false);
            let escolher = |_a: bool, _i: Option<PathBuf>| {
                chamou.set(true);
                Ok(None)
            };
            let r = super::super::listagens_import_core(&state, None, None, escolher, |_| {});
            assert!(matches!(r, Err(AppError::Unauthenticated)));
            state.open_session("admin@admin.com").unwrap();
            let r = super::super::listagens_import_core(&state, None, None, escolher, |_| {});
            assert!(matches!(r, Err(AppError::OrgUnauthorized(_))));
            let r = super::super::listagens_import_core(
                &state,
                Some(vec![dir.path().to_string_lossy().into_owned()]),
                None,
                escolher,
                |_| {},
            );
            assert!(matches!(r, Err(AppError::OrgUnauthorized(_))));
            assert!(!chamou.get(), "diálogo aberto antes do gate");
        }

        #[test]
        fn listagens_import_escolhe_pasta_ou_arquivos_e_cancelar_devolve_none() {
            let dir = tempfile::tempdir().unwrap();
            let state = estado_em_disco(dir.path());
            com_sessao(&state);
            let visto = std::cell::RefCell::new(Vec::new());
            let cancela = |a: bool, _i: Option<PathBuf>| {
                visto.borrow_mut().push(a);
                Ok(None)
            };
            // sem paths -> diálogo; padrão = pasta; cancelar -> None
            assert!(super::super::listagens_import_core(&state, None, None, cancela, |_| {}).unwrap().is_none());
            assert!(super::super::listagens_import_core(&state, Some(vec![]), Some("pasta".into()), cancela, |_| {}).unwrap().is_none());
            assert!(super::super::listagens_import_core(&state, Some(vec!["  ".into()]), Some("arquivos".into()), cancela, |_| {}).unwrap().is_none());
            assert_eq!(*visto.borrow(), vec![false, false, true]);

            // com paths -> não abre diálogo; pasta vazia -> validação
            let nunca = |_a: bool, _i: Option<PathBuf>| -> Result<Option<Vec<PathBuf>>, AppError> {
                panic!("não deveria abrir diálogo")
            };
            let vazia = tempfile::tempdir().unwrap();
            let r = super::super::listagens_import_core(
                &state,
                Some(vec![vazia.path().to_string_lossy().into_owned()]),
                None,
                nunca,
                |_| {},
            );
            assert!(matches!(r, Err(AppError::Validation(_))));
        }

        #[test]
        fn listagens_import_emite_progresso_e_importa() {
            use crate::listagens_cota::fixtures::{escrever_listagem_sintetica, LinhaSintetica};
            let dir = tempfile::tempdir().unwrap();
            let state = estado_em_disco(dir.path());
            com_sessao(&state);
            let pasta = tempfile::tempdir().unwrap();
            escrever_listagem_sintetica(
                &pasta.path().join("listagem_2024_1.xlsx"),
                None,
                &[LinhaSintetica {
                    matricula: "1", nome: "Ana Teste Um", curso: "C", situacao: "S", sexo: "F",
                    nascimento: "01/01/2000", forma: "F", cota: None,
                }],
            )
            .unwrap();
            let mut fases = Vec::new();
            let r = super::super::listagens_import_core(
                &state,
                Some(vec![pasta.path().to_string_lossy().into_owned()]),
                None,
                |_, _| Ok(None),
                |p| fases.push(p.fase),
            )
            .unwrap()
            .unwrap();
            assert_eq!(r.pessoas_agrupadas, 1);
            assert_eq!(fases.last().map(String::as_str), Some("concluido"));
            // o banco interativo enxerga o que a conexão ETL gravou
            assert!(super::super::listagens_cota_status_core(&state).unwrap().carregado);
        }
    }

    /// SEP-031 B-07 / FR-012: nenhum comando abre um diálogo do sistema de
    /// arquivos nem lê um arquivo escolhido pelo usuário antes de verificar a
    /// sessão. Os comandos dependem do runtime do Tauri (diálogo nativo), então a
    /// ordem é verificada no próprio fonte — o mesmo recurso que o registry usa
    /// para conferir as páginas do frontend.
    #[test]
    fn session_is_checked_before_any_file_dialog_or_user_file_read() {
        let source = include_str!("commands.rs");
        let source = &source[..source.find("#[cfg(test)]\nmod tests").unwrap()];
        let triggers = [".dialog()", "std::fs::read(&chosen)", "std::fs::read_to_string(&chosen)"];
        let mut offenders = Vec::new();

        for chunk in source.split("#[tauri::command").skip(1) {
            let name = chunk
                .split("fn ")
                .nth(1)
                .and_then(|s| s.split('(').next())
                .unwrap_or("?")
                .trim();
            let first_trigger = triggers.iter().filter_map(|t| chunk.find(t)).min();
            let Some(trigger_at) = first_trigger else { continue };
            let gate_at = ["require_session()", "require_egressos_dados_session()"]
                .iter()
                .filter_map(|g| chunk.find(g))
                .min();
            if gate_at.map_or(true, |g| g > trigger_at) {
                offenders.push(name.to_string());
            }
        }
        assert!(offenders.is_empty(), "abrem diálogo/leem arquivo antes da sessão: {offenders:?}");
    }
}

/// SEP-043 (T066/T067): gate dos 5 comandos de `listagens_cota_*`.
#[cfg(test)]
mod listagens_gate {
    use crate::db;
    use crate::error::AppError;
    use crate::state::AppState;
    use std::path::PathBuf;

    fn estado() -> AppState {
        AppState::new(db::open_in_memory().unwrap(), PathBuf::from(":memory:"))
    }

    /// O gate é a PRIMEIRA instrução do corpo do comando (FR-022).
    fn gate_na_primeira_linha(nome: &str) {
        let source = include_str!("commands.rs");
        let source = &source[..source.find("#[cfg(test)]\nmod tests").unwrap()];
        let assinatura = format!("pub fn {nome}(");
        let inicio = source
            .find(&assinatura)
            .unwrap_or_else(|| panic!("comando {nome} inexistente"));
        let resto = &source[inicio..];
        let corpo = &resto[resto.find(") -> ").unwrap()..];
        let corpo = &corpo[corpo.find("{\n").unwrap() + 2..];
        let primeira = corpo.lines().find(|l| !l.trim().is_empty()).unwrap().trim();
        assert_eq!(
            primeira, "state.require_egressos_dados_session()?;",
            "{nome}: o gate deve ser a 1ª linha"
        );
    }

    #[test]
    fn os_cinco_comandos_tem_o_gate_na_primeira_linha() {
        for nome in [
            "listagens_cota_status",
            "listagens_cota_import",
            "listagens_cota_get_view",
            "listagens_cota_list_review",
            "listagens_cota_clear",
        ] {
            gate_na_primeira_linha(nome);
        }
    }

    #[test]
    fn clear_sem_login_e_sem_sessao_egressos_e_recusado_sem_tocar_nos_dados() {
        let state = estado();
        state
            .db()
            .unwrap()
            .execute(
                "INSERT INTO lc_arquivos (nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, \
                 linhas_rejeitadas, avisos_json, importado_em) VALUES ('a.xlsx', 2024, 1, 0, 0, 0, '[]', 'x')",
                [],
            )
            .unwrap();
        assert!(matches!(
            super::listagens_clear_core(&state),
            Err(AppError::Unauthenticated)
        ));
        state.open_session("admin@admin.com").unwrap();
        assert!(matches!(
            super::listagens_clear_core(&state),
            Err(AppError::OrgUnauthorized(_))
        ));
        let n: i64 = state
            .db()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM lc_arquivos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "dados preservados quando o gate recusa");
    }

    #[test]
    fn clear_com_sessao_apaga_e_devolve_o_resumo() {
        let state = estado();
        state.open_session("admin@admin.com").unwrap();
        state
            .open_egressos_dados_session("fulano", "ifesserra-lab", "ghp_token_1234")
            .unwrap();
        state
            .db()
            .unwrap()
            .execute(
                "INSERT INTO lc_arquivos (nome_arquivo, ano, semestre, linhas_lidas, linhas_validas, \
                 linhas_rejeitadas, avisos_json, importado_em) VALUES ('a.xlsx', 2024, 1, 0, 0, 0, '[]', 'x')",
                [],
            )
            .unwrap();
        let r = super::listagens_clear_core(&state).unwrap();
        assert_eq!(r.arquivos_removidos, 1);
        let r = super::listagens_clear_core(&state).unwrap();
        assert_eq!(
            (r.arquivos_removidos, r.matriculas_removidas, r.pessoas_removidas),
            (0, 0, 0)
        );
    }
}

/// SEP-043 (T070/T071): `listagens_cota_list_review`.
#[cfg(test)]
mod listagens_review {
    use crate::db;
    use crate::error::AppError;
    use crate::listagens_cota::Data;
    use crate::state::AppState;
    use std::path::PathBuf;

    fn hoje() -> Data {
        Data::novo(2026, 6, 1).unwrap()
    }

    fn estado_com_sessao() -> AppState {
        let state = AppState::new(db::open_in_memory().unwrap(), PathBuf::from(":memory:"));
        state.open_session("admin@admin.com").unwrap();
        state
            .open_egressos_dados_session("fulano", "ifesserra-lab", "ghp_token_1234")
            .unwrap();
        state
    }

    /// Duas bolsistas sem correspondência (uma remunerada, uma voluntária).
    fn semear(state: &AppState) {
        let itens = serde_json::json!([
            {"id": 1, "person_id": 1, "person_name": "Zeta Sintetica", "status": "Ativa",
             "start_date": "2026-01-01 00:00:00.000000", "end_date": null,
             "fellowship": {"name": "B", "value": 400.0, "sponsor_name": "Fapes"}},
            {"id": 2, "person_id": 2, "person_name": "Alfa Sintetica", "status": "Ativa",
             "start_date": "2026-01-01 00:00:00.000000", "end_date": null,
             "fellowship": {"name": "B", "value": 0.0, "sponsor_name": "Voluntário"}},
        ]);
        state
            .db()
            .unwrap()
            .execute(
                "INSERT INTO hv2_advisorships (id, name, advisorships) VALUES (1, 'i', ?1)",
                [itens.to_string()],
            )
            .unwrap();
    }

    #[test]
    fn sem_sessao_o_gate_recusa_antes_de_validar_ou_ler() {
        let state = AppState::new(db::open_in_memory().unwrap(), PathBuf::from(":memory:"));
        let r = super::listagens_review_core(&state, None, None, hoje());
        assert!(matches!(r, Err(AppError::Unauthenticated)));
        state.open_session("admin@admin.com").unwrap();
        let r = super::listagens_review_core(&state, Some("invalido".into()), Some("x".into()), hoje());
        assert!(matches!(r, Err(AppError::OrgUnauthorized(_))), "gate antes da validação");
    }

    #[test]
    fn repassa_filtro_e_situacao_opcionais() {
        let state = estado_com_sessao();
        semear(&state);
        let ids = |f: Option<&str>, s: Option<&str>| -> Vec<i64> {
            super::listagens_review_core(&state, f.map(String::from), s.map(String::from), hoje())
                .unwrap()
                .iter()
                .map(|i| i.person_id)
                .collect()
        };
        assert_eq!(ids(None, None), vec![2, 1], "padrão = todas; ordenadas pelo nome");
        assert_eq!(ids(Some("remunerada"), None), vec![1]);
        assert_eq!(ids(Some("voluntaria"), Some("sem_correspondencia")), vec![2]);
        assert!(ids(None, Some("ambiguo")).is_empty());
        let r = super::listagens_review_core(&state, None, Some("outra".into()), hoje());
        assert!(matches!(r, Err(AppError::Validation(_))));
        let r = super::listagens_review_core(&state, Some("outro".into()), None, hoje());
        assert!(matches!(r, Err(AppError::Validation(_))));
    }
}
