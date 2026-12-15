//! Lógica pura da sincronização com o GitHub (SEP-034).
//!
//! Nada aqui conhece Tauri nem HTTP: parsing de URL, política de privacidade
//! (FR-005), limites de tamanho (Q3) e o armazenamento local da configuração
//! (`sync_config.json`, R4/R10). Testável sem rede e sem janela — o cliente
//! HTTP de verdade mora em `sync_github.rs`.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Limite desta entrega para download e envio (Q1/Q3 da spec: 100 MB).
pub const MAX_TRANSFER_BYTES: usize = 100 * 1024 * 1024;

/// Evento de progresso `sync://progress` (research R6, FR-008). Fases:
/// download started→transferring→importing→done|failed;
/// upload started→committing→done|failed.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SyncProgress {
    pub operation: &'static str,
    pub project: String,
    pub phase: &'static str,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
}

/// Arquivo de configuração no app-data (research R4).
pub const SYNC_CONFIG_FILE: &str = "sync_config.json";

/// Projetos conhecidos. A partir da SEP-039, todos os 5 projetos suportados
/// (`horizon`, `horizon_v2`, `src`, `egressos` e `egressos_dados`) permitem download e envio.
pub const PROJECTS: [&str; 5] = ["horizon", "horizon_v2", "src", "egressos", "egressos_dados"];

pub const DEFAULT_EGRESSOS_DADOS_REPO: &str = "ifesserra-lab/egressos-dados";
pub const DEFAULT_EGRESSOS_DADOS_BRANCH: &str = "main";
pub const DEFAULT_EGRESSOS_DADOS_PATH: &str = ".";

/// Caminho padrão do arquivo de curadoria do Horizon v2 (`SEP-047` / Issue #7).
pub const DEFAULT_HORIZON_V2_CURATION_PATH: &str = "data/curation/horizon_curations.json";

/// Caminhos padrão de curadoria e relatório para `src` (`extensoes`) e `egressos_dados` (`SEP-054` / Issue #17).
pub const DEFAULT_SRC_CURATION_PATH: &str = "estado/curadoria.json";
pub const DEFAULT_EGRESSOS_DADOS_CURATION_PATH: &str = "data/curadoria.json";
pub const DEFAULT_SRC_REPORT_URL: &str = "https://ifesserra-lab.github.io/extensoes/api/curadoria_relatorio.json";

/// Representa uma branch existente em um repositório GitHub consultado via API (`SEP-038`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RemoteBranchInfo {
    pub name: String,
    pub commit_sha: String,
}

/// Parâmetros opcionais de controle de branch enviados no momento do upload (`SEP-038`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct UploadBranchOptions {
    #[serde(default)]
    pub create_new_branch: bool,
    #[serde(default)]
    pub base_branch: Option<String>,
    #[serde(default)]
    pub new_branch: Option<String>,
    #[serde(default)]
    pub target_branch: Option<String>,
}

/// Plano de branch resolvido e validado para uma operação de upload (`SEP-038`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedBranchPlan {
    pub create_new_branch: bool,
    pub base_branch: String,
    pub publish_branch: String,
}

impl UploadBranchOptions {
    /// Resolve qual branch servirá de base (`base_branch`) e em qual branch o
    /// commit será publicado (`publish_branch`), validando ambas.
    pub fn resolve(
        &self,
        project: &str,
        configured_branch: &str,
    ) -> Result<ResolvedBranchPlan, AppError> {
        let default_base = if configured_branch.trim().is_empty() {
            "main"
        } else {
            configured_branch.trim()
        };

        if self.create_new_branch {
            let base_branch = self
                .base_branch
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default_base)
                .to_string();
            validate_branch(&base_branch)?;

            let publish_branch = self
                .new_branch
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or_else(|| generate_branch_name(project));
            validate_branch(&publish_branch)?;

            Ok(ResolvedBranchPlan {
                create_new_branch: true,
                base_branch,
                publish_branch,
            })
        } else {
            let base_branch = self
                .base_branch
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default_base)
                .to_string();
            validate_branch(&base_branch)?;

            let publish_branch = self
                .target_branch
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default_base)
                .to_string();
            validate_branch(&publish_branch)?;

            Ok(ResolvedBranchPlan {
                create_new_branch: false,
                base_branch,
                publish_branch,
            })
        }
    }
}

/// Gera um nome de branch válido e determinístico com prefixo `update/{project}-{timestamp}` (`SEP-038`).
pub fn generate_branch_name(project: &str) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let clean_project = if project.trim().is_empty() {
        "dados"
    } else {
        project.trim()
    };
    format!("update/{clean_project}-{secs}")
}

/// Destino/envio de UM projeto (FR-004: configurações separadas — os
/// repositórios dos dois projetos são gits separados).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ProjectSyncConfig {
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_source_url: Option<String>,
}

/// Conteúdo completo de `sync_config.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SyncConfigFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gemini_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gemini_model: Option<String>,
    #[serde(default)]
    pub projects: HashMap<String, ProjectSyncConfig>,
}

pub const DEFAULT_GEMINI_MODEL: &str = "gemini-3.8-flash";

/// Normaliza e resolve o modelo do Gemini para garantir o uso de modelos ativos,
/// migrando silenciosamente apenas o modelo descontinuado gemini-2.5-flash (404).
pub fn resolve_gemini_model(model: Option<&str>) -> &str {
    match model {
        Some(m) if !m.trim().is_empty() && m.trim() != "gemini-2.5-flash" => {
            m.trim()
        }
        _ => DEFAULT_GEMINI_MODEL,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GeminiTokenStatusView {
    pub has_token: bool,
    pub token_hint: Option<String>,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GeminiTokenTestResult {
    pub valid: bool,
    pub model: String,
    pub message: String,
}

/// Default manual: `version` começa em 1 (o derive daria 0).
impl Default for SyncConfigFile {
    fn default() -> Self {
        Self {
            version: default_version(),
            token: None,
            gemini_token: None,
            gemini_model: None,
            projects: HashMap::new(),
        }
    }
}

fn default_version() -> u32 {
    1
}

impl SyncConfigFile {
    pub fn project(&self, project: &str) -> Option<&ProjectSyncConfig> {
        self.projects.get(project)
    }

    pub fn project_mut(&mut self, project: &str) -> &mut ProjectSyncConfig {
        self.projects.entry(project.to_string()).or_default()
    }
}

/// Últimos 4 caracteres do token para a UI (FR-006: o valor completo nunca
/// atravessa IPC de volta). Sem token → `None`.
pub fn token_hint(token: &Option<String>) -> Option<String> {
    token.as_ref().map(|t| {
        let chars: Vec<char> = t.chars().collect();
        let tail: String = chars
            .iter()
            .rev()
            .take(4)
            .rev()
            .collect();
        tail
    })
}

// --------------------------------------------------------------- validação

/// `owner/name`, sem espaços, ambos não vazios (data-model.md).
pub fn validate_repo(repo: &str) -> Result<(), AppError> {
    let parts: Vec<&str> = repo.split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|p| p.trim().is_empty())
        || repo.split_whitespace().count() != 1
    {
        return Err(AppError::SyncConfig(
            "Repositório deve estar no formato 'owner/name' (ex.: 'rafaeldeps/research-sync').".into(),
        ));
    }
    Ok(())
}

/// Branch não vazia, sem espaços, sem `..`, sem começar com `-` ou `/`, nem terminar com `/` ou `.lock` (data-model.md).
pub fn validate_branch(branch: &str) -> Result<(), AppError> {
    let trimmed = branch.trim();
    if trimmed.is_empty()
        || branch.split_whitespace().count() != 1
        || trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.ends_with('/')
        || trimmed.ends_with(".lock")
        || trimmed.contains("..")
    {
        return Err(AppError::SyncConfig(
            "Branch não pode ficar vazia, conter espaços ou '..', começar com '-' ou '/', nem terminar com '/' ou '.lock'.".into(),
        ));
    }
    Ok(())
}

/// Caminho não vazio, sem `..`, `.zip` para o Horizon legado e `.json` para o Horizon v2 e SRC (data-model.md).
pub fn validate_path(project: &str, path: &str) -> Result<(), AppError> {
    if path.trim().is_empty() {
        return Err(AppError::SyncConfig(
            "Caminho do arquivo no repositório não pode ficar vazio.".into(),
        ));
    }
    if path.split('/').any(|seg| seg == "..") {
        return Err(AppError::SyncConfig(
            "Caminho não pode conter '..'.".into(),
        ));
    }
    if project == "horizon" && !path.to_ascii_lowercase().ends_with(".zip") {
        return Err(AppError::SyncConfig(
            "O export do Horizon é o zip canônico: o caminho deve terminar em '.zip'.".into(),
        ));
    }
    if project == "horizon_v2" && !path.to_ascii_lowercase().ends_with(".json") {
        return Err(AppError::SyncConfig(
            "O envio do Horizon é o arquivo de curadoria JSON (ex.: 'data/curation/horizon_curations.json'): o caminho deve terminar em '.json'.".into(),
        ));
    }
    if project == "src" && !path.to_ascii_lowercase().ends_with(".json") {
        return Err(AppError::SyncConfig(
            "O export do SRC é o JSON consolidado: o caminho deve terminar em '.json'.".into(),
        ));
    }
    Ok(())
}

/// Validação completa do destino de um projeto.
pub fn validate_project_config(
    project: &str,
    config: &ProjectSyncConfig,
) -> Result<(), AppError> {
    ensure_known_project(project)?;
    validate_repo(&config.repo)?;
    validate_branch(&config.branch)?;
    validate_path(project, &config.path)
}

pub fn ensure_known_project(project: &str) -> Result<(), AppError> {
    if PROJECTS.contains(&project) {
        Ok(())
    } else {
        Err(AppError::SyncConfig(format!(
            "Projeto desconhecido: {project}"
        )))
    }
}

/// Política de envio para o GitHub (`SEP-054` / Issue #17): `egressos` (site)
/// passa a ser somente leitura — correções devem ir para `egressos_dados`.
pub fn check_upload_allowed(project: &str) -> Result<(), AppError> {
    match project {
        "horizon" | "horizon_v2" | "src" | "egressos_dados" => Ok(()),
        "egressos" => Err(AppError::SyncConfig(
            "O projeto Egressos (site) é somente leitura. Envie correções pelo projeto Egressos — Dados."
                .into(),
        )),
        other => Err(AppError::SyncConfig(format!(
            "Projeto desconhecido: {other}"
        ))),
    }
}

// ------------------------------------------------------------------- URLs

/// Origem de download normalizada (research R2): um arquivo em branch/ref ou
/// um asset de release.
#[derive(Clone, Debug, PartialEq)]
pub enum NormalizedSource {
    /// Contents API: `GET /repos/{owner}/{repo}/contents/{path}?ref={reference}`
    File {
        owner: String,
        repo: String,
        reference: String,
        path: String,
    },
    /// Release Assets API: localizar o asset por tag+nome e baixar em octet-stream.
    ReleaseAsset {
        owner: String,
        repo: String,
        tag: String,
        asset: String,
    },
}

impl NormalizedSource {
    /// Extensão do arquivo de origem (".zip"/".json") para validar contra o projeto.
    pub fn file_name(&self) -> &str {
        match self {
            Self::File { path, .. } => path.rsplit('/').next().unwrap_or(path),
            Self::ReleaseAsset { asset, .. } => asset,
        }
    }

    pub fn owner(&self) -> &str {
        match self {
            Self::File { owner, .. } | Self::ReleaseAsset { owner, .. } => owner,
        }
    }

    pub fn repo(&self) -> &str {
        match self {
            Self::File { repo, .. } | Self::ReleaseAsset { repo, .. } => repo,
        }
    }
}

fn is_namespaced_branch_prefix(segment: &str) -> bool {
    matches!(
        segment,
        "update" | "feature" | "fix" | "hotfix" | "release"
    )
}

/// Aceita as três formas declaradas na spec (raw, blob, release asset) e
/// normaliza para a Contents/Assets API. Qualquer outra URL → `validation`.
pub fn normalize_url(url: &str) -> Result<NormalizedSource, AppError> {
    let parsed = url::Url::parse(url)
        .map_err(|_| AppError::Validation(format!("URL inválida: {url}")))?;

    if parsed.scheme() != "https" {
        return Err(AppError::Validation(
            "Use uma URL https de arquivo do GitHub (raw, blob ou release asset).".into(),
        ));
    }

    let segments: Vec<String> = parsed
        .path_segments()
        .map(|s| s.map(|p| p.to_string()).collect())
        .unwrap_or_default();

    match parsed.host_str() {
        Some("raw.githubusercontent.com") => {
            // /{owner}/{repo}/{ref}/{path...}
            if segments.len() < 4 {
                return Err(AppError::Validation(
                    "URL raw esperada: https://raw.githubusercontent.com/{owner}/{repo}/{ref}/{caminho}".into(),
                ));
            }
            let (reference, path) = if is_namespaced_branch_prefix(&segments[2]) && segments.len() >= 5 {
                (
                    format!("{}/{}", segments[2], segments[3]),
                    segments[4..].join("/"),
                )
            } else {
                (segments[2].clone(), segments[3..].join("/"))
            };
            Ok(NormalizedSource::File {
                owner: segments[0].clone(),
                repo: segments[1].clone(),
                reference,
                path,
            })
        }
        Some("github.com") => {
            match segments.as_slice() {
                [owner, repo, kind, reference, path @ ..] if kind == "blob" && !path.is_empty() => {
                    let (resolved_ref, resolved_path) =
                        if is_namespaced_branch_prefix(reference) && path.len() >= 2 {
                            (format!("{}/{}", reference, path[0]), path[1..].join("/"))
                        } else {
                            (reference.clone(), path.join("/"))
                        };
                    Ok(NormalizedSource::File {
                        owner: owner.clone(),
                        repo: repo.clone(),
                        reference: resolved_ref,
                        path: resolved_path,
                    })
                }
                [owner, repo, k1, k2, tag, asset] if k1 == "releases" && k2 == "download" => {
                    Ok(NormalizedSource::ReleaseAsset {
                        owner: owner.clone(),
                        repo: repo.clone(),
                        tag: tag.clone(),
                        asset: asset.clone(),
                    })
                }
                _ => Err(AppError::Validation(
                    "URL do GitHub esperada: .../blob/{ref}/{caminho} ou .../releases/download/{tag}/{arquivo}".into(),
                )),
            }
        }
        _ => Err(AppError::Validation(
            "Só URLs de github.com e raw.githubusercontent.com são aceitas nesta versão.".into(),
        )),
    }
}

/// Origem de download de diretório do Egressos no GitHub (`SEP-035`, `FR-011`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EgressosDirSource {
    pub owner: String,
    pub repo: String,
    pub reference: String,
    pub dir: String,
}

/// Normaliza uma URL de pasta ou repositório do GitHub para o projeto Egressos (`FR-011`):
/// - `https://github.com/{owner}/{repo}/tree/{ref}/{dir...}` → `(owner, repo, ref, dir)`
/// - `https://github.com/{owner}/{repo}/tree/{ref}` → `(owner, repo, ref, "dados")`
/// - `https://github.com/{owner}/{repo}` → `(owner, repo, "main", "dados")`
pub fn normalize_egressos_source(url: &str) -> Result<EgressosDirSource, AppError> {
    let parsed = url::Url::parse(url.trim())
        .map_err(|_| AppError::Validation(format!("URL inválida: {url}")))?;

    if parsed.scheme() != "https" || parsed.host_str() != Some("github.com") {
        return Err(AppError::Validation(
            "Use uma URL https://github.com/{owner}/{repo}/tree/{branch}/{pasta} para baixar a pasta dados/ do Egressos.".into(),
        ));
    }

    let segments: Vec<String> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(|p| p.to_string()).collect())
        .unwrap_or_default();

    let (owner, repo, reference, dir) = match segments.as_slice() {
        [owner, repo] => (
            owner.clone(),
            repo.trim_end_matches(".git").to_string(),
            "main".to_string(),
            "dados".to_string(),
        ),
        [owner, repo, kind, reference] if kind == "tree" => (
            owner.clone(),
            repo.trim_end_matches(".git").to_string(),
            reference.clone(),
            "dados".to_string(),
        ),
        [owner, repo, kind, reference, dir_parts @ ..] if kind == "tree" && !dir_parts.is_empty() => {
            if is_namespaced_branch_prefix(reference) {
                let full_ref = format!("{}/{}", reference, dir_parts[0]);
                let resolved_dir = if dir_parts.len() == 1 {
                    "dados".to_string()
                } else {
                    dir_parts[1..].join("/")
                };
                (
                    owner.clone(),
                    repo.trim_end_matches(".git").to_string(),
                    full_ref,
                    resolved_dir,
                )
            } else {
                (
                    owner.clone(),
                    repo.trim_end_matches(".git").to_string(),
                    reference.clone(),
                    dir_parts.join("/"),
                )
            }
        }
        _ => {
            return Err(AppError::Validation(
                "URL do Egressos esperada: https://github.com/{owner}/{repo}/tree/{branch}/{pasta} ou https://github.com/{owner}/{repo}".into(),
            ));
        }
    };

    validate_repo(&format!("{owner}/{repo}"))
        .map_err(|e| AppError::Validation(e.to_string()))?;
    validate_branch(&reference)
        .map_err(|e| AppError::Validation(e.to_string()))?;
    validate_path("egressos", &dir)
        .map_err(|e| AppError::Validation(e.to_string()))?;

    Ok(EgressosDirSource {
        owner,
        repo,
        reference,
        dir: dir.trim_matches('/').to_string(),
    })
}

/// Normaliza uma URL de repositório ou pasta do GitHub para o projeto `egressos_dados` (`SEP-037`, `FR-010`):
/// - `https://github.com/{owner}/{repo}` → `(owner, repo, "main", ".")`
/// - `https://github.com/{owner}/{repo}/tree/{ref}` → `(owner, repo, ref, ".")`
/// - `https://github.com/{owner}/{repo}/tree/{ref}/data` → `(owner, repo, ref, ".")` (pois `alunos.json` fica na raiz e os demais em `data/`)
/// - `https://github.com/{owner}/{repo}/tree/{ref}/{subdir}` → `(owner, repo, ref, subdir)`
pub fn normalize_egressos_dados_source(url: &str) -> Result<EgressosDirSource, AppError> {
    let parsed = url::Url::parse(url.trim())
        .map_err(|_| AppError::Validation(format!("URL inválida: {url}")))?;

    if parsed.scheme() != "https" || parsed.host_str() != Some("github.com") {
        return Err(AppError::Validation(
            "Use uma URL https://github.com/{owner}/{repo} ou https://github.com/{owner}/{repo}/tree/{branch} para baixar o repositório egressos-dados.".into(),
        ));
    }

    let segments: Vec<String> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(|p| p.to_string()).collect())
        .unwrap_or_default();

    let (owner, repo, reference, dir) = match segments.as_slice() {
        [owner, repo] => (
            owner.clone(),
            repo.trim_end_matches(".git").to_string(),
            "main".to_string(),
            ".".to_string(),
        ),
        [owner, repo, kind, reference] if kind == "tree" => (
            owner.clone(),
            repo.trim_end_matches(".git").to_string(),
            reference.clone(),
            ".".to_string(),
        ),
        [owner, repo, kind, reference, dir_parts @ ..] if kind == "tree" && !dir_parts.is_empty() => {
            if is_namespaced_branch_prefix(reference) {
                let full_ref = format!("{}/{}", reference, dir_parts[0]);
                let rem = if dir_parts.len() == 1 {
                    ".".to_string()
                } else {
                    let joined = dir_parts[1..].join("/");
                    if joined == "data" {
                        ".".to_string()
                    } else {
                        joined
                    }
                };
                (
                    owner.clone(),
                    repo.trim_end_matches(".git").to_string(),
                    full_ref,
                    rem,
                )
            } else {
                let joined = dir_parts.join("/");
                let normalized_dir = if joined == "data" {
                    ".".to_string()
                } else {
                    joined
                };
                (
                    owner.clone(),
                    repo.trim_end_matches(".git").to_string(),
                    reference.clone(),
                    normalized_dir,
                )
            }
        }
        _ => {
            return Err(AppError::Validation(
                "URL de egressos-dados esperada: https://github.com/{owner}/{repo} ou https://github.com/{owner}/{repo}/tree/{branch}".into(),
            ));
        }
    };

    validate_repo(&format!("{owner}/{repo}"))
        .map_err(|e| AppError::Validation(e.to_string()))?;
    validate_branch(&reference)
        .map_err(|e| AppError::Validation(e.to_string()))?;
    validate_path("egressos_dados", &dir)
        .map_err(|e| AppError::Validation(e.to_string()))?;

    Ok(EgressosDirSource {
        owner,
        repo,
        reference,
        dir: dir.trim_matches('/').to_string(),
    })
}

// ------------------------------------------------------------- persistência

/// Visão da configuração que atravessa o IPC (T005). O valor completo do
/// token NUNCA retorna ao front-end — só presença + últimos 4 caracteres
/// (FR-006, contracts/ipc-commands.md).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SyncConfigView {
    pub repo: String,
    pub branch: String,
    pub path: String,
    pub last_source_url: Option<String>,
    pub has_token: bool,
    pub token_hint: Option<String>,
}

/// Visão do destino para o front-end (contracts/ipc-commands.md).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CheckDestinationView {
    pub repo: String,
    pub branch: String,
    pub path: String,
    pub branch_exists: bool,
    pub file_exists: bool,
    pub file_sha: Option<String>,
}

pub fn sha1_hex(data: &[u8]) -> String {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

/// Calcula o Git blob SHA-1 canônico (`blob <len>\0<bytes>`).
pub fn git_blob_sha(bytes: &[u8]) -> String {
    let header = format!("blob {}\0", bytes.len());
    let mut payload = Vec::with_capacity(header.len() + bytes.len());
    payload.extend_from_slice(header.as_bytes());
    payload.extend_from_slice(bytes);
    sha1_hex(&payload)
}


/// Retorna a configuração efetiva de um projeto (vazia se o curador ainda não
/// salvou um destino em `sync_config.json`, ou com os defaults da organização
/// `ifesserra-lab/egressos-dados` para `egressos_dados`).
pub fn effective_project_config(project: &str, file: &SyncConfigFile) -> ProjectSyncConfig {
    if let Some(cfg) = file.project(project) {
        if !cfg.repo.trim().is_empty() {
            let mut resolved = cfg.clone();
            if project == "horizon_v2"
                && (resolved.path.trim().is_empty()
                    || resolved.path.trim().to_ascii_lowercase().ends_with(".zip"))
            {
                resolved.path = DEFAULT_HORIZON_V2_CURATION_PATH.to_string();
            } else if project == "src"
                && (resolved.path.trim().is_empty()
                    || resolved.path.trim() == "dados/src_consolidado.json")
            {
                resolved.path = DEFAULT_SRC_CURATION_PATH.to_string();
            }
            return resolved;
        }
    }
    if project == "egressos_dados" {
        return ProjectSyncConfig {
            repo: DEFAULT_EGRESSOS_DADOS_REPO.to_string(),
            branch: DEFAULT_EGRESSOS_DADOS_BRANCH.to_string(),
            path: DEFAULT_EGRESSOS_DADOS_PATH.to_string(),
            last_source_url: Some(format!(
                "https://github.com/{DEFAULT_EGRESSOS_DADOS_REPO}"
            )),
        };
    }
    let mut cfg = file.project(project).cloned().unwrap_or_default();
    if project == "horizon_v2"
        && (cfg.path.trim().is_empty() || cfg.path.trim().to_ascii_lowercase().ends_with(".zip"))
    {
        cfg.path = DEFAULT_HORIZON_V2_CURATION_PATH.to_string();
    } else if project == "src"
        && (cfg.path.trim().is_empty() || cfg.path.trim() == "dados/src_consolidado.json")
    {
        cfg.path = DEFAULT_SRC_CURATION_PATH.to_string();
    }
    cfg
}

/// Monta a visão de um projeto a partir do arquivo carregado. Projeto sem
/// configuração salva → campos vazios (ou defaults canônicos para `egressos`).
pub fn config_view(project: &str, file: &SyncConfigFile) -> Result<SyncConfigView, AppError> {
    ensure_known_project(project)?;
    let cfg = effective_project_config(project, file);
    Ok(SyncConfigView {
        repo: cfg.repo,
        branch: cfg.branch,
        path: cfg.path,
        last_source_url: cfg.last_source_url,
        has_token: file.token.is_some(),
        token_hint: token_hint(&file.token),
    })
}

/// Constrói a visão pública do token Gemini (FR-001, FR-002: nunca expõe a chave completa).
pub fn gemini_token_view(file: &SyncConfigFile) -> GeminiTokenStatusView {
    GeminiTokenStatusView {
        has_token: file.gemini_token.is_some(),
        token_hint: token_hint(&file.gemini_token),
        model: resolve_gemini_model(file.gemini_model.as_deref()).to_string(),
    }
}

/// Consulta o status atual do token Gemini a partir de `sync_config.json`.
pub fn gemini_token_status(data_dir: &Path) -> Result<GeminiTokenStatusView, AppError> {
    let file = load_config(data_dir)?;
    Ok(gemini_token_view(&file))
}

/// Salva ou atualiza a chave do Gemini e o modelo preferencial em `sync_config.json` (permissão `0600`).
pub fn save_gemini_token(
    data_dir: &Path,
    token: &str,
    model: Option<&str>,
) -> Result<GeminiTokenStatusView, AppError> {
    let token = token.trim();
    let mut file = load_config(data_dir)?;
    if token.is_empty() {
        if file.gemini_token.is_none() {
            return Err(AppError::SyncConfig(
                "Chave de API do Gemini não pode ficar vazia.".into(),
            ));
        }
    } else {
        file.gemini_token = Some(token.to_string());
    }
    let resolved = resolve_gemini_model(model);
    file.gemini_model = Some(resolved.to_string());
    save_config(data_dir, &file)?;
    Ok(gemini_token_view(&file))
}

/// Remove a chave do Gemini de `sync_config.json`.
pub fn remove_gemini_token(data_dir: &Path) -> Result<(), AppError> {
    let mut file = load_config(data_dir)?;
    file.gemini_token = None;
    save_config(data_dir, &file)?;
    Ok(())
}

/// Salva o destino de um projeto após validar (regras do data-model.md).
/// O token e os demais projetos são preservados no arquivo.
pub fn set_project_config(
    data_dir: &Path,
    project: &str,
    repo: &str,
    branch: &str,
    path: &str,
) -> Result<SyncConfigFile, AppError> {
    let mut file = load_config(data_dir)?;
    let cfg = ProjectSyncConfig {
        repo: repo.trim().to_string(),
        branch: branch.trim().to_string(),
        path: path.trim().to_string(),
        last_source_url: file.project(project).and_then(|p| p.last_source_url.clone()),
    };
    validate_project_config(project, &cfg)?;
    file.projects.insert(project.to_string(), cfg);
    save_config(data_dir, &file)?;
    Ok(file)
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SYNC_CONFIG_FILE)
}

/// Lê `sync_config.json`. Arquivo ausente → configuração vazia default;
/// conteúdo ilegível → `sync_config` (não corrompemos por cima sem avisar).
pub fn load_config(data_dir: &Path) -> Result<SyncConfigFile, AppError> {
    let path = config_path(data_dir);
    if !path.exists() {
        return Ok(SyncConfigFile::default());
    }
    let text = std::fs::read_to_string(&path)?;
    serde_json::from_str(&text)
        .map_err(|e| AppError::SyncConfig(format!("configuração de sincronização ilegível: {e}")))
}

/// Gravação atômica (R10): escreve `.tmp` + rename, e restringe a permissão
/// em Unix (0600) — o arquivo contém o token.
pub fn save_config(data_dir: &Path, config: &SyncConfigFile) -> Result<(), AppError> {
    std::fs::create_dir_all(data_dir)?;
    let path = config_path(data_dir);
    let tmp = data_dir.join(format!("{SYNC_CONFIG_FILE}.tmp"));
    let json = serde_json::to_string_pretty(config)?;

    std::fs::write(&tmp, json.as_bytes())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }

    std::fs::rename(&tmp, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    // ------------------------------------------------------------- T004

    #[test]
    fn config_ausente_vira_default_sem_erro() {
        let d = dir();
        let cfg = load_config(d.path()).unwrap();
        assert_eq!(cfg.version, 1);
        assert!(cfg.token.is_none());
        assert!(cfg.projects.is_empty());
    }

    #[test]
    fn config_salva_e_recarrega_com_token_e_projetos() {
        let d = dir();
        let mut cfg = SyncConfigFile::default();
        cfg.token = Some("ghp_abc".into());
        cfg.project_mut("horizon").repo = "rafaeldeps/research-sync".into();
        cfg.project_mut("horizon").branch = "main".into();
        cfg.project_mut("horizon").path = "exports/exports_canonical.zip".into();
        cfg.project_mut("src").repo = "rafaeldeps/src-sync".into();
        save_config(d.path(), &cfg).unwrap();

        let loaded = load_config(d.path()).unwrap();
        assert_eq!(loaded, cfg);
        assert_eq!(loaded.project("src").unwrap().repo, "rafaeldeps/src-sync");
    }

    #[test]
    fn gemini_config_salva_recarrega_e_remove() {
        let d = dir();
        let status_init = gemini_token_status(d.path()).unwrap();
        assert!(!status_init.has_token);
        assert_eq!(status_init.model, DEFAULT_GEMINI_MODEL);

        let saved = save_gemini_token(d.path(), "AIzaSy1234567890abcd", Some("gemini-3.8-flash")).unwrap();
        assert!(saved.has_token);
        assert_eq!(saved.token_hint.as_deref(), Some("abcd"));
        assert_eq!(saved.model, "gemini-3.8-flash");

        // Modelos legados como gemini-2.5-flash são automaticamente migrados para gemini-3.8-flash
        let legacy_saved = save_gemini_token(d.path(), "AIzaSy1234567890abcd", Some("gemini-2.5-flash")).unwrap();
        assert_eq!(legacy_saved.model, DEFAULT_GEMINI_MODEL);

        // Recarregar
        let loaded = gemini_token_status(d.path()).unwrap();
        assert_eq!(loaded, saved);

        // Atualizar apenas o modelo com token vazio preserva a chave salva
        let updated_model_only = save_gemini_token(d.path(), "", Some("gemini-3.5-flash-lite")).unwrap();
        assert!(updated_model_only.has_token);
        assert_eq!(updated_model_only.token_hint.as_deref(), Some("abcd"));
        assert_eq!(updated_model_only.model, "gemini-3.5-flash-lite");

        // O token completo nunca aparece na view
        let json = serde_json::to_string(&loaded).unwrap();
        assert!(!json.contains("AIzaSy1234567890abcd"));

        // Remover
        remove_gemini_token(d.path()).unwrap();
        let after_remove = gemini_token_status(d.path()).unwrap();
        assert!(!after_remove.has_token);
        assert!(after_remove.token_hint.is_none());

        // Tentar salvar token vazio sem token previo falha
        let err_empty = save_gemini_token(d.path(), "   ", Some("gemini-3.8-flash"));
        assert!(err_empty.is_err());
    }

    #[test]
    fn config_gravacao_e_atomica_e_deixa_sem_tmp() {
        let d = dir();
        let cfg = SyncConfigFile::default();
        save_config(d.path(), &cfg).unwrap();
        assert!(config_path(d.path()).exists());
        assert!(!d.path().join(format!("{SYNC_CONFIG_FILE}.tmp")).exists());
    }

    // ------------------------------------------------------------- T005

    #[test]
    fn config_view_nunca_expoe_o_token_completo() {
        let mut file = SyncConfigFile::default();
        file.token = Some("ghp_1234567890abcd".into());
        file.project_mut("horizon").repo = "a/b".into();

        let view = config_view("horizon", &file).unwrap();
        assert!(view.has_token);
        assert_eq!(view.token_hint.as_deref(), Some("abcd"));
        // O valor completo não aparece em nenhuma parte da view serializada.
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("ghp_1234567890abcd"));
    }

    #[test]
    fn config_view_de_projeto_vazio_nao_e_erro() {
        let file = SyncConfigFile::default();
        let view = config_view("src", &file).unwrap();
        assert_eq!(view.repo, "");
        assert!(!view.has_token);
        assert_eq!(config_view("outro", &file).unwrap_err().kind(), "sync_config");
    }

    #[test]
    fn set_project_config_valida_e_preserva_o_resto_do_arquivo() {
        let d = dir();
        let mut file = SyncConfigFile::default();
        file.token = Some("ghp_token".into());
        file.project_mut("src").repo = "a/src".into();
        file.project_mut("src").branch = "main".into();
        file.project_mut("src").path = "dados/src.json".into();
        save_config(d.path(), &file).unwrap();

        let saved = set_project_config(
            d.path(),
            "horizon",
            "rafaeldeps/sync",
            "main",
            "exports/exports_canonical.zip",
        )
        .unwrap();

        // Token e SRC preservados; horizon gravado.
        assert_eq!(saved.token.as_deref(), Some("ghp_token"));
        assert_eq!(saved.project("src").unwrap().repo, "a/src");
        assert_eq!(saved.project("horizon").unwrap().path, "exports/exports_canonical.zip");
        // Persistiu de fato.
        assert_eq!(load_config(d.path()).unwrap().project("horizon").unwrap().branch, "main");

        // Destino inválido → sync_config, nada gravado.
        let err = set_project_config(d.path(), "horizon", "sem-barra", "main", "a.zip").unwrap_err();
        assert_eq!(err.kind(), "sync_config");
    }

    #[test]
    fn set_project_config_preserva_last_source_url() {
        let d = dir();
        let mut file = SyncConfigFile::default();
        file.project_mut("horizon").last_source_url =
            Some("https://raw.githubusercontent.com/a/b/main/x.zip".into());
        save_config(d.path(), &file).unwrap();

        let saved = set_project_config(d.path(), "horizon", "a/b", "main", "x.zip").unwrap();
        assert_eq!(
            saved.project("horizon").unwrap().last_source_url.as_deref(),
            Some("https://raw.githubusercontent.com/a/b/main/x.zip")
        );
    }

    #[cfg(unix)]
    #[test]
    fn config_tem_permissao_restrita_0600() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir();
        save_config(d.path(), &SyncConfigFile::default()).unwrap();
        let mode = std::fs::metadata(config_path(d.path())).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn config_ilegivel_da_erro_de_config() {
        let d = dir();
        std::fs::write(config_path(d.path()), "{isso não é json").unwrap();
        let err = load_config(d.path()).unwrap_err();
        assert_eq!(err.kind(), "sync_config");
    }

    #[test]
    fn token_hint_mostra_so_os_ultimos_4() {
        assert_eq!(
            token_hint(&Some("ghp_abcdefghij".into())).unwrap(),
            "ghij"
        );
        assert!(token_hint(&None).is_none());
    }

    // -------------------------------------------------------- validações

    #[test]
    fn repo_valida_formato_owner_name() {
        assert!(validate_repo("rafaeldeps/research-sync").is_ok());
        assert_eq!(validate_repo("so-owner").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_repo("a b/c").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_repo("a//").unwrap_err().kind(), "sync_config");
    }

    #[test]
    fn branch_valida_regras() {
        assert!(validate_branch("main").is_ok());
        assert!(validate_branch("release/v2").is_ok());
        assert_eq!(validate_branch("").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_branch("duas palavras").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_branch("-flag").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_branch("/inicio").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_branch("fim/").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_branch("branch.lock").unwrap_err().kind(), "sync_config");
        assert_eq!(validate_branch("a..b").unwrap_err().kind(), "sync_config");
    }

    #[test]
    fn generate_branch_name_e_upload_branch_options_resolve_seguem_regras_sep038() {
        let generated = generate_branch_name("horizon");
        assert!(generated.starts_with("update/horizon-"));
        assert!(validate_branch(&generated).is_ok());

        // Modo criar nova branch com nome em branco -> gera update/<project>-<stamp>
        let opts_auto = UploadBranchOptions {
            create_new_branch: true,
            base_branch: None,
            new_branch: Some("   ".into()),
            target_branch: None,
        };
        let resolved_auto = opts_auto.resolve("src", "main").unwrap();
        assert!(resolved_auto.create_new_branch);
        assert_eq!(resolved_auto.base_branch, "main");
        assert!(resolved_auto.publish_branch.starts_with("update/src-"));

        // Modo criar nova branch com base_branch customizada e new_branch explícita
        let opts_custom = UploadBranchOptions {
            create_new_branch: true,
            base_branch: Some("develop".into()),
            new_branch: Some("curadoria/lote-1".into()),
            target_branch: None,
        };
        let resolved_custom = opts_custom.resolve("egressos", "main").unwrap();
        assert!(resolved_custom.create_new_branch);
        assert_eq!(resolved_custom.base_branch, "develop");
        assert_eq!(resolved_custom.publish_branch, "curadoria/lote-1");

        // Modo enviar na branch selecionada
        let opts_existing = UploadBranchOptions {
            create_new_branch: false,
            base_branch: None,
            new_branch: None,
            target_branch: Some("homologacao".into()),
        };
        let resolved_existing = opts_existing.resolve("egressos_dados", "main").unwrap();
        assert!(!resolved_existing.create_new_branch);
        assert_eq!(resolved_existing.base_branch, "main");
        assert_eq!(resolved_existing.publish_branch, "homologacao");

        // Nome inválido de nova branch -> sync_config
        let opts_invalid = UploadBranchOptions {
            create_new_branch: true,
            base_branch: Some("main".into()),
            new_branch: Some("branch invalida com espaco".into()),
            target_branch: None,
        };
        assert_eq!(
            opts_invalid.resolve("horizon", "main").unwrap_err().kind(),
            "sync_config"
        );
    }

    #[test]
    fn path_valida_regras_zip_no_horizon_e_json_no_src() {
        assert!(validate_path("horizon", "exports/exports_canonical.zip").is_ok());
        assert_eq!(
            validate_path("horizon", "exports/consolidado.json").unwrap_err().kind(),
            "sync_config"
        );
        assert_eq!(
            validate_path("horizon", "a/../b.zip").unwrap_err().kind(),
            "sync_config"
        );
        // SEP-038 (FR-003): SRC agora faz upload do JSON consolidado e exige .json
        assert!(validate_path("src", "dados/consolidado.json").is_ok());
        assert_eq!(
            validate_path("src", "dados/consolidado.zip").unwrap_err().kind(),
            "sync_config"
        );
        assert_eq!(validate_path("src", "").unwrap_err().kind(), "sync_config");
    }

    // ------------------------------------------------------------ política

    #[test]
    fn envio_dos_projetos_ativos_e_permitido_e_egressos_bloqueado_somente_leitura() {
        assert!(check_upload_allowed("horizon").is_ok());
        assert!(check_upload_allowed("horizon_v2").is_ok());
        assert!(check_upload_allowed("src").is_ok());
        assert!(check_upload_allowed("egressos_dados").is_ok());
        assert_eq!(
            check_upload_allowed("egressos").unwrap_err().kind(),
            "sync_config"
        );
        assert_eq!(
            check_upload_allowed("outro").unwrap_err().kind(),
            "sync_config"
        );
    }

    // --------------------------------------------------------------- URLs

    #[test]
    fn normaliza_url_raw() {
        let src = normalize_url(
            "https://raw.githubusercontent.com/rafaeldeps/research-sync/main/exports/exports_canonical.zip",
        )
        .unwrap();
        assert_eq!(
            src,
            NormalizedSource::File {
                owner: "rafaeldeps".into(),
                repo: "research-sync".into(),
                reference: "main".into(),
                path: "exports/exports_canonical.zip".into(),
            }
        );
        assert_eq!(src.file_name(), "exports_canonical.zip");
    }

    #[test]
    fn normaliza_url_blob() {
        let src = normalize_url(
            "https://github.com/rafaeldeps/research-sync/blob/main/dados/src_consolidado.json",
        )
        .unwrap();
        assert_eq!(
            src,
            NormalizedSource::File {
                owner: "rafaeldeps".into(),
                repo: "research-sync".into(),
                reference: "main".into(),
                path: "dados/src_consolidado.json".into(),
            }
        );
    }

    #[test]
    fn normaliza_url_release_asset() {
        let src = normalize_url(
            "https://github.com/rafaeldeps/research-sync/releases/download/v1.2.0/exports_canonical.zip",
        )
        .unwrap();
        assert_eq!(
            src,
            NormalizedSource::ReleaseAsset {
                owner: "rafaeldeps".into(),
                repo: "research-sync".into(),
                tag: "v1.2.0".into(),
                asset: "exports_canonical.zip".into(),
            }
        );
        assert_eq!(src.file_name(), "exports_canonical.zip");
    }

    #[test]
    fn rejeita_urls_fora_do_github_e_malformadas() {
        assert_eq!(
            normalize_url("https://gitlab.com/a/b/-/raw/main/x.zip").unwrap_err().kind(),
            "validation"
        );
        assert_eq!(
            normalize_url("https://github.com/rafaeldeps/research-sync").unwrap_err().kind(),
            "validation"
        );
        assert_eq!(normalize_url("não é url").unwrap_err().kind(), "validation");
        assert_eq!(
            normalize_url("http://github.com/a/b/blob/main/x.zip").unwrap_err().kind(),
            "validation"
        );
    }

    #[test]
    fn git_blob_sha_calcula_hash_canonico() {
        assert_eq!(
            git_blob_sha(b"hello world\n"),
            "3b18e512dba79e4c8300dd08aeb37f8e728b8dad"
        );
    }

    // --------------------------------------------------------- SEP-035 (T029)

    #[test]
    fn egressos_esta_nos_projetos_e_bloqueado_para_upload_somente_leitura() {
        assert!(PROJECTS.contains(&"egressos"));
        assert!(check_upload_allowed("egressos").is_err());
        assert!(validate_path("egressos", "dados").is_ok());
        assert!(validate_path("egressos", "sub/dados").is_ok());
        assert_eq!(
            validate_path("egressos", "").unwrap_err().kind(),
            "sync_config"
        );
        assert_eq!(
            validate_path("egressos", "../dados").unwrap_err().kind(),
            "sync_config"
        );
    }

    #[test]
    fn normalize_egressos_source_aceita_tree_e_repo_raiz() {
        let s1 = normalize_egressos_source(
            "https://github.com/thiagodeps/egressos/tree/main/dados",
        )
        .unwrap();
        assert_eq!(
            s1,
            EgressosDirSource {
                owner: "thiagodeps".into(),
                repo: "egressos".into(),
                reference: "main".into(),
                dir: "dados".into(),
            }
        );

        let s2 = normalize_egressos_source("https://github.com/thiagodeps/egressos").unwrap();
        assert_eq!(
            s2,
            EgressosDirSource {
                owner: "thiagodeps".into(),
                repo: "egressos".into(),
                reference: "main".into(),
                dir: "dados".into(),
            }
        );

        assert_eq!(
            normalize_egressos_source("http://github.com/thiagodeps/egressos")
                .unwrap_err()
                .kind(),
            "validation"
        );
    }

    #[test]
    fn egressos_dados_tem_defaults_ifesserra_lab_e_normaliza_url() {
        assert!(PROJECTS.contains(&"egressos_dados"));
        assert!(check_upload_allowed("egressos_dados").is_ok());

        let file = SyncConfigFile::default();
        let cfg = effective_project_config("egressos_dados", &file);
        assert_eq!(cfg.repo, "ifesserra-lab/egressos-dados");
        assert_eq!(cfg.branch, "main");
        assert_eq!(cfg.path, ".");

        let s1 = normalize_egressos_dados_source("https://github.com/ifesserra-lab/egressos-dados")
            .unwrap();
        assert_eq!(
            s1,
            EgressosDirSource {
                owner: "ifesserra-lab".into(),
                repo: "egressos-dados".into(),
                reference: "main".into(),
                dir: ".".into(),
            }
        );

        let s2 = normalize_egressos_dados_source(
            "https://github.com/ifesserra-lab/egressos-dados/tree/main/data",
        )
        .unwrap();
        assert_eq!(s2.dir, ".");

        let s3 = normalize_egressos_dados_source(
            "https://github.com/ifesserra-lab/egressos-dados/tree/update/egressos_dados-20261105-150000",
        )
        .unwrap();
        assert_eq!(s3.reference, "update/egressos_dados-20261105-150000");
        assert_eq!(s3.dir, ".");

        let s4 = normalize_egressos_source(
            "https://github.com/thiagodeps/egressos/tree/update/egressos-20261105-150000/dados",
        )
        .unwrap();
        assert_eq!(s4.reference, "update/egressos-20261105-150000");
        assert_eq!(s4.dir, "dados");

        let s5 = normalize_url(
            "https://raw.githubusercontent.com/owner/src-repo/update/src-20261105-150000/dados/src_consolidado.json",
        )
        .unwrap();
        assert_eq!(
            s5,
            NormalizedSource::File {
                owner: "owner".into(),
                repo: "src-repo".into(),
                reference: "update/src-20261105-150000".into(),
                path: "dados/src_consolidado.json".into(),
            }
        );
    }

    #[test]
    fn horizon_v2_project_is_supported_and_isolated_from_horizon_legacy() {
        assert!(PROJECTS.contains(&"horizon_v2"));
        assert!(ensure_known_project("horizon_v2").is_ok());
        assert!(check_upload_allowed("horizon_v2").is_ok());
        assert!(validate_path("horizon_v2", DEFAULT_HORIZON_V2_CURATION_PATH).is_ok());
        assert_eq!(
            validate_path("horizon_v2", "exports/exports_canonical.zip")
                .unwrap_err()
                .kind(),
            "sync_config"
        );
        // Horizon legado continua exigindo .zip
        assert!(validate_path("horizon", "exports/exports_canonical.zip").is_ok());

        // Caminho vazio ou .zip legado em horizon_v2 migra automaticamente para data/curation/horizon_curations.json
        let mut legacy_file = SyncConfigFile::default();
        legacy_file.projects.insert(
            "horizon_v2".into(),
            ProjectSyncConfig {
                repo: "ifesserra-lab/horizon_etl".into(),
                branch: "main".into(),
                path: "data/exports/exports_canonical.zip".into(),
                last_source_url: None,
            },
        );
        let migrated = effective_project_config("horizon_v2", &legacy_file);
        assert_eq!(migrated.path, DEFAULT_HORIZON_V2_CURATION_PATH);

        let empty_default = effective_project_config("horizon_v2", &SyncConfigFile::default());
        assert_eq!(empty_default.path, DEFAULT_HORIZON_V2_CURATION_PATH);

        let d = dir();
        set_project_config(d.path(), "horizon", "legacy/repo", "main", "legacy.zip").unwrap();
        set_project_config(
            d.path(),
            "horizon_v2",
            "v2/repo",
            "develop",
            DEFAULT_HORIZON_V2_CURATION_PATH,
        )
        .unwrap();

        let loaded = load_config(d.path()).unwrap();
        assert_eq!(loaded.project("horizon").unwrap().repo, "legacy/repo");
        assert_eq!(loaded.project("horizon_v2").unwrap().repo, "v2/repo");
        assert_eq!(loaded.project("horizon_v2").unwrap().branch, "develop");
        assert_eq!(
            loaded.project("horizon_v2").unwrap().path,
            DEFAULT_HORIZON_V2_CURATION_PATH
        );
    }
}

