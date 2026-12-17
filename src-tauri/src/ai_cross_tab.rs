//! ai_cross_tab.rs — Motor da 6ª Aba (Assistente Analítico Global com Cruzamento Multi-Aba).
//!
//! Responsabilidades:
//! - Visão consolidada do status de carregamento das 5 abas (`horizon-v2`, `horizon`, `src`,
//!   `egressos`, `egressos-dados`);
//! - Construção de contexto consolidado multi-aba com bloqueio rigoroso de PII (CPFs, e-mails
//!   pessoais e tabelas PII de SRC e Egressos — Dados nunca saem do SQLite);
//! - Cruzamento local normalizado por dimensões comuns (`campus`, `ano`, `curso`, `categoria`,
//!   `resumo_abas`) com geração de séries comparativas multi-aba e infográficos SVG/PNG;
//! - Persistência isolada de gráficos fixados na tabela `global_pinned_charts` (`exported: false`).

use crate::ai_chatbot::{
    build_workspace_context, generate_svg_infographic, CrossTabSeries, GeneratedChartPayload,
};
use crate::analytics::{ChartItem, FilterSpec};
use crate::error::AppError;
use base64::Engine;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const DATA_TAB_SCOPES: &[&str] = &[
    "horizon-v2",
    "horizon",
    "src",
    "egressos",
    "egressos-dados",
];

pub fn scope_display_label(scope: &str) -> &'static str {
    match scope {
        "horizon-v2" => "Horizon",
        "horizon" => "Horizon Legacy",
        "src" => "SRC",
        "egressos" => "Egressos",
        "egressos-dados" => "Egressos — Dados",
        "global" => "IA Global",
        _ => "Base",
    }
}

pub fn scope_color(scope: &str) -> &'static str {
    match scope {
        "horizon-v2" => "#2563eb",
        "horizon" => "#6366f1",
        "src" => "#059669",
        "egressos" => "#d97706",
        "egressos-dados" => "#db2777",
        _ => "#475569",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceOverviewItem {
    pub scope: String,
    pub label: String,
    pub active: bool,
    pub total_records: i64,
    pub tables_with_data: usize,
    pub total_tables: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GlobalWorkspacesOverview {
    pub workspaces: Vec<WorkspaceOverviewItem>,
    pub active_count: usize,
    pub total_records: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AskGlobalAiInput {
    pub message: String,
    #[serde(default)]
    pub selected_scopes: Vec<String>,
    #[serde(default)]
    pub generate_image: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GlobalPinnedChartRecord {
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: String,
    pub source_scopes: Vec<String>,
    pub cross_dimension: Option<String>,
    pub chart: GeneratedChartPayload,
    pub image_data_url: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PinGlobalChartInput {
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub source_scopes: Vec<String>,
    pub cross_dimension: Option<String>,
    pub chart: GeneratedChartPayload,
    pub image_data_url: Option<String>,
}

/// Normaliza uma lista de escopos de abas para consulta global.
/// Se vazia, retorna todas as 5 abas de dados.
pub fn normalize_selected_scopes(scopes: &[String]) -> Result<Vec<String>, AppError> {
    if scopes.is_empty() {
        return Ok(DATA_TAB_SCOPES.iter().map(|s| s.to_string()).collect());
    }
    let mut out = Vec::new();
    for s in scopes {
        let trimmed = s.trim();
        if !DATA_TAB_SCOPES.contains(&trimmed) {
            return Err(AppError::Validation(format!(
                "Aba inválida para consulta global: '{trimmed}'. Válidas: {:?}",
                DATA_TAB_SCOPES
            )));
        }
        if !out.iter().any(|x| x == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    Ok(out)
}

/// Normaliza rótulos textuais para cruzamento entre bases heterogêneas (sem acentos, minúsculas).
pub fn normalize_cross_key(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    let mut out = String::with_capacity(lower.len());
    for ch in lower.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ã' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'õ' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => ch,
        };
        if mapped.is_alphanumeric() || mapped == ' ' {
            out.push(mapped);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Retorna a visão consolidada de carregamento das 5 abas de dados.
pub fn get_global_workspaces_overview(conn: &Connection) -> Result<GlobalWorkspacesOverview, AppError> {
    let mut workspaces = Vec::with_capacity(DATA_TAB_SCOPES.len());
    let mut active_count = 0usize;
    let mut total_records = 0i64;

    for &scope in DATA_TAB_SCOPES {
        let ctx = build_workspace_context(conn, scope, "")?;
        let tables_with_data = ctx.table_counts.iter().filter(|(_, c)| *c > 0).count();
        let total_tables = ctx.table_counts.len();
        let active = ctx.total_records > 0;
        if active {
            active_count += 1;
        }
        total_records += ctx.total_records;
        workspaces.push(WorkspaceOverviewItem {
            scope: scope.to_string(),
            label: scope_display_label(scope).to_string(),
            active,
            total_records: ctx.total_records,
            tables_with_data,
            total_tables,
        });
    }

    Ok(GlobalWorkspacesOverview {
        workspaces,
        active_count,
        total_records,
    })
}

/// Coleta agregações anonimizadas por campus para uma aba específica.
fn aggregate_campus_for_scope(conn: &Connection, scope: &str) -> Vec<(String, usize)> {
    let sql_opt = match scope {
        "horizon-v2" => Some(
            "SELECT COALESCE(NULLIF(TRIM(campus), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
             FROM hv2_researchers GROUP BY lbl ORDER BY cnt DESC LIMIT 15",
        ),
        "horizon" => Some(
            "SELECT COALESCE(NULLIF(TRIM(campus), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
             FROM researchers GROUP BY lbl ORDER BY cnt DESC LIMIT 15",
        ),
        "src" => Some(
            "SELECT COALESCE(NULLIF(TRIM(campus), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
             FROM src_acoes GROUP BY lbl ORDER BY cnt DESC LIMIT 15",
        ),
        _ => None,
    };

    if let Some(sql) = sql_opt {
        if let Ok(mut stmt) = conn.prepare(sql) {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                let list: Vec<(String, usize)> = rows
                    .filter_map(Result::ok)
                    .map(|(k, v)| (k, v.max(0) as usize))
                    .collect();
                if !list.is_empty() {
                    return list;
                }
            }
        }
    }

    // Fallback para Horizon v2 / Legacy usando contagem de campi cadastrados ou iniciativas
    if scope == "horizon-v2" || scope == "horizon" {
        let tbl = if scope == "horizon-v2" { "hv2_campuses" } else { "campuses" };
        if let Ok(mut stmt) = conn.prepare(&format!(
            "SELECT COALESCE(NULLIF(TRIM(name), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
             FROM {tbl} GROUP BY lbl ORDER BY cnt DESC LIMIT 15"
        )) {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                return rows
                    .filter_map(Result::ok)
                    .map(|(k, v)| (k, v.max(0) as usize))
                    .collect();
            }
        }
    }

    Vec::new()
}

/// Coleta agregações anonimizadas por ano para uma aba específica.
fn aggregate_year_for_scope(conn: &Connection, scope: &str) -> Vec<(String, usize)> {
    if scope == "src" {
        let mut counts: HashMap<String, usize> = HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT raw_json, processo FROM src_acoes") {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0).unwrap_or_default(),
                    r.get::<_, Option<String>>(1).unwrap_or(None),
                ))
            }) {
                for (raw_json, processo) in rows.filter_map(Result::ok) {
                    let mut year_found: Option<String> = None;
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_json) {
                        for k in ["ano", "year", "data_inicio", "inicio", "periodo"] {
                            if let Some(s) = v.get(k).and_then(|x| x.as_str()) {
                                if let Some(y) = extract_four_digit_year(s) {
                                    year_found = Some(y);
                                    break;
                                }
                            } else if let Some(n) = v.get(k).and_then(|x| x.as_i64()) {
                                if (1990..=2100).contains(&n) {
                                    year_found = Some(n.to_string());
                                    break;
                                }
                            }
                        }
                    }
                    if year_found.is_none() {
                        if let Some(p) = processo.as_deref() {
                            year_found = extract_four_digit_year(p);
                        }
                    }
                    if let Some(y) = year_found {
                        *counts.entry(y).or_insert(0) += 1;
                    }
                }
            }
        }
        let mut list: Vec<(String, usize)> = counts.into_iter().collect();
        list.sort_by(|a, b| b.0.cmp(&a.0));
        list.truncate(15);
        return list;
    }

    let sql_opt = match scope {
        "horizon-v2" => Some(
            "SELECT CAST(year AS TEXT) AS lbl, COUNT(*) AS cnt FROM hv2_articles \
             WHERE year IS NOT NULL AND TRIM(CAST(year AS TEXT)) != '' \
             GROUP BY lbl ORDER BY lbl DESC LIMIT 15",
        ),
        "horizon" => Some(
            "SELECT CAST(year AS TEXT) AS lbl, COUNT(*) AS cnt FROM articles \
             WHERE year IS NOT NULL AND TRIM(CAST(year AS TEXT)) != '' \
             GROUP BY lbl ORDER BY lbl DESC LIMIT 15",
        ),
        _ => None,
    };

    if let Some(sql) = sql_opt {
        if let Ok(mut stmt) = conn.prepare(sql) {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                return rows
                    .filter_map(Result::ok)
                    .filter(|(k, _)| k.chars().all(|c| c.is_ascii_digit()) && k.len() == 4)
                    .map(|(k, v)| (k, v.max(0) as usize))
                    .collect();
            }
        }
    }
    Vec::new()
}

fn extract_four_digit_year(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    for i in 0..=bytes.len() - 4 {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            if let Ok(s) = std::str::from_utf8(&bytes[i..i + 4]) {
                if let Ok(y) = s.parse::<u32>() {
                    if (1990..=2100).contains(&y) {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Coleta agregações anonimizadas por curso ou categoria a partir das tabelas JSON de Egressos / Egressos-Dados ou áreas do Horizon / modalidades SRC.
fn aggregate_category_or_course_for_scope(
    conn: &Connection,
    scope: &str,
    dimension: &str,
) -> Vec<(String, usize)> {
    match scope {
        "horizon-v2" => {
            let sql = "SELECT COALESCE(NULLIF(TRIM(name), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
                       FROM hv2_knowledge_areas GROUP BY lbl ORDER BY cnt DESC LIMIT 15";
            if let Ok(mut stmt) = conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    return rows
                        .filter_map(Result::ok)
                        .map(|(k, v)| (k, v.max(0) as usize))
                        .collect();
                }
            }
        }
        "horizon" => {
            let sql = "SELECT COALESCE(NULLIF(TRIM(name), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
                       FROM knowledge_areas GROUP BY lbl ORDER BY cnt DESC LIMIT 15";
            if let Ok(mut stmt) = conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    return rows
                        .filter_map(Result::ok)
                        .map(|(k, v)| (k, v.max(0) as usize))
                        .collect();
                }
            }
        }
        "src" => {
            let col = if dimension == "curso" { "campus" } else { "tipo" };
            let sql = format!(
                "SELECT COALESCE(NULLIF(TRIM({col}), ''), 'Não informado') AS lbl, COUNT(*) AS cnt \
                 FROM src_acoes GROUP BY lbl ORDER BY cnt DESC LIMIT 15"
            );
            if let Ok(mut stmt) = conn.prepare(&sql) {
                if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    return rows
                        .filter_map(Result::ok)
                        .map(|(k, v)| (k, v.max(0) as usize))
                        .collect();
                }
            }
        }
        "egressos" => {
            // Apenas colunas agregadas não-PII (curso/categoria) dos arquivos públicos de egressos
            if let Ok(mut stmt) = conn.prepare(
                "SELECT r.data_json FROM egressos_rows r \
                 JOIN egressos_files f ON f.id = r.file_id \
                 WHERE f.file_key LIKE '%curso%' OR f.file_key LIKE '%perfil%' LIMIT 400",
            ) {
                let mut counts: HashMap<String, usize> = HashMap::new();
                if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                    for raw in rows.filter_map(Result::ok) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                            let key = v
                                .get("curso")
                                .or_else(|| v.get("Curso"))
                                .or_else(|| v.get("categoria"))
                                .or_else(|| v.get("label"))
                                .and_then(|x| x.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty());
                            if let Some(k) = key {
                                *counts.entry(k.to_string()).or_insert(0) += 1;
                            }
                        }
                    }
                }
                let mut list: Vec<(String, usize)> = counts.into_iter().collect();
                list.sort_by(|a, b| b.1.cmp(&a.1));
                list.truncate(15);
                return list;
            }
        }
        "egressos-dados" => {
            // Proteção estrita de PII: conta apenas por nome de arquivo/seção não-PII
            if let Ok(mut stmt) = conn.prepare(
                "SELECT f.file_key, COUNT(r.id) AS cnt \
                 FROM egressos_dados_files f \
                 LEFT JOIN egressos_dados_rows r ON r.file_id = f.id \
                 WHERE LOWER(f.file_key) NOT LIKE '%pii%' AND LOWER(f.file_key) NOT LIKE '%cpf%' \
                 GROUP BY f.file_key ORDER BY cnt DESC LIMIT 15",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    return rows
                        .filter_map(Result::ok)
                        .map(|(k, v)| (k, v.max(0) as usize))
                        .collect();
                }
            }
        }
        _ => {}
    }
    Vec::new()
}

/// Constrói o prompt de sistema consolidado para a 6ª aba (IA Global),
/// contendo exclusivamente metadados, contagens agregadas e distribuições anonimizadas.
pub fn build_global_system_prompt(
    conn: &Connection,
    selected_scopes: &[String],
) -> Result<String, AppError> {
    let scopes = normalize_selected_scopes(selected_scopes)?;
    let mut sections = Vec::new();
    let mut grand_total = 0i64;

    for scope in &scopes {
        let ctx = build_workspace_context(conn, scope, "")?;
        grand_total += ctx.total_records;
        let label = scope_display_label(scope);
        let campus_top = aggregate_campus_for_scope(conn, scope);
        let year_top = aggregate_year_for_scope(conn, scope);

        let mut sec = format!(
            "=== ABA: {label} (id: '{scope}') ===\n\
             Status: {} | Total de registros: {}\n\
             Tabelas e contagens: {:?}\n",
            if ctx.total_records > 0 { "ATIVA" } else { "VAZIA" },
            ctx.total_records,
            ctx.table_counts
        );
        if !campus_top.is_empty() {
            sec.push_str(&format!("Top por campus (anonimizado): {:?}\n", &campus_top[..campus_top.len().min(8)]));
        }
        if !year_top.is_empty() {
            sec.push_str(&format!("Top por ano (anonimizado): {:?}\n", &year_top[..year_top.len().min(8)]));
        }
        sections.push(sec);
    }

    let prompt = format!(
        "Você é o Assistente Analítico Global (6ª Aba — IA Global) do ResearchHub (Portal do Professor IFES Serra).
Você tem visão consolidada das seguintes abas selecionadas pelo curador: {scopes:?}.
Total consolidado de registros nas abas selecionadas: {grand_total}.

DADOS CONSOLIDADOS DAS ABAS (EXCLUSIVAMENTE AGREGADOS E ANONIMIZADOS):
{joined}

DIRETRIZES FUNDAMENTAIS DA 6ª ABA GLOBAL:
1. Responda SEMPRE em português claro, profissional e estruturado com Markdown.
2. SEMPRE cite explicitamente de qual aba veio cada número (ex.: **Horizon**, **Horizon Legacy**, **SRC**, **Egressos**, **Egressos — Dados**).
3. Se alguma aba selecionada estiver VAZIA (0 registros), informe claramente isso sem inventar números.
4. NUNCA exponha ou solicite dados pessoais sensíveis (CPFs, e-mails pessoais, telefones ou registros individuais PII).
5. CRUZAMENTO DE DADOS E GRÁFICOS MULTI-ABA:
   - Quando o usuário pedir comparações, cruzamentos entre abas, gráficos ou imagens, inclua no array 'charts' um ou mais gráficos.
   - Para gráficos que cruzam múltiplas abas, defina:
     - \"kind\": \"grouped_bar\"
     - \"cross_dimension\": \"campus\" | \"ano\" | \"curso\" | \"categoria\" | \"resumo_abas\"
     - \"source_scopes\": lista das abas comparadas (ex.: [\"horizon-v2\", \"src\"])
   - Para gráficos de uma única aba, defina \"kind\": \"bar\" | \"column\" | \"donut\" e \"source_scopes\": [\"<aba>\"] com \"items\" preenchidos.
6. Retorne SEMPRE JSON válido no formato:
{{
  \"answer_markdown\": \"resposta completa em markdown com tabelas comparativas\",
  \"charts\": [
    {{
      \"title\": \"Comparativo por Campus (Horizon vs SRC)\",
      \"subtitle\": \"Cruzamento entre abas locais\",
      \"kind\": \"grouped_bar\",
      \"cross_dimension\": \"campus\",
      \"source_scopes\": [\"horizon-v2\", \"src\"],
      \"items\": []
    }}
  ]
}}",
        scopes = scopes,
        grand_total = grand_total,
        joined = sections.join("\n"),
    );

    Ok(prompt)
}

/// Computa localmente um gráfico cruzado multi-série entre abas para uma dimensão comum.
pub fn evaluate_cross_tab_chart(
    conn: &Connection,
    title: &str,
    subtitle: Option<String>,
    dimension: &str,
    source_scopes: &[String],
) -> Result<GeneratedChartPayload, AppError> {
    let scopes = normalize_selected_scopes(source_scopes)?;
    let dim = dimension.trim().to_lowercase();

    if dim == "resumo_abas" || dim == "totais_abas" || dim == "abas" {
        let overview = get_global_workspaces_overview(conn)?;
        let mut items = Vec::new();
        let mut total_sum = 0usize;
        for ws in overview.workspaces {
            if scopes.contains(&ws.scope) {
                let c = ws.total_records.max(0) as usize;
                total_sum += c;
                items.push(ChartItem {
                    label: ws.label,
                    count: c,
                    secondary_value: None,
                    formatted_value: None,
                    percentage: 0.0,
                });
            }
        }
        if total_sum > 0 {
            for it in &mut items {
                it.percentage = ((it.count as f64 / total_sum as f64) * 1000.0).round() / 10.0;
            }
        }
        let img = if !items.is_empty() {
            Some(generate_svg_infographic(
                title,
                subtitle.as_deref().or(Some("Comparativo consolidado das abas")),
                &items,
                "bar",
            ))
        } else {
            None
        };
        return Ok(GeneratedChartPayload {
            title: title.to_string(),
            subtitle,
            kind: "bar".to_string(),
            entity: "global".to_string(),
            group_by: "resumo_abas".to_string(),
            metric: "count".to_string(),
            metric_field: None,
            filter_spec: FilterSpec::default(),
            items,
            image_data_url: img,
            source_scopes: scopes,
            cross_dimension: Some("resumo_abas".to_string()),
            categories: Vec::new(),
            series: Vec::new(),
        });
    }

    // Coleta por aba e normaliza chaves para alinhar categorias entre bases heterogêneas
    let mut per_scope: Vec<(String, HashMap<String, usize>)> = Vec::new();
    let mut display_labels: HashMap<String, String> = HashMap::new();
    let mut totals_by_key: BTreeMap<String, usize> = BTreeMap::new();

    for scope in &scopes {
        let raw_pairs = match dim.as_str() {
            "campus" | "campi" | "unidade" => aggregate_campus_for_scope(conn, scope),
            "ano" | "anos" | "year" => aggregate_year_for_scope(conn, scope),
            "curso" | "cursos" => aggregate_category_or_course_for_scope(conn, scope, "curso"),
            _ => aggregate_category_or_course_for_scope(conn, scope, "categoria"),
        };
        let mut map = HashMap::new();
        for (raw_label, count) in raw_pairs {
            let norm = normalize_cross_key(&raw_label);
            if norm.is_empty() {
                continue;
            }
            display_labels.entry(norm.clone()).or_insert(raw_label);
            *map.entry(norm.clone()).or_insert(0) += count;
            *totals_by_key.entry(norm).or_insert(0) += count;
        }
        per_scope.push((scope.clone(), map));
    }

    let mut ranked_keys: Vec<(String, usize)> = totals_by_key.into_iter().collect();
    ranked_keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked_keys.truncate(10);

    let categories: Vec<String> = ranked_keys
        .iter()
        .map(|(k, _)| display_labels.get(k).cloned().unwrap_or_else(|| k.clone()))
        .collect();

    let mut series = Vec::new();
    for (scope, map) in &per_scope {
        let values: Vec<usize> = ranked_keys
            .iter()
            .map(|(k, _)| *map.get(k).unwrap_or(&0))
            .collect();
        if values.iter().any(|&v| v > 0) {
            series.push(CrossTabSeries {
                scope: scope.clone(),
                label: scope_display_label(scope).to_string(),
                color: Some(scope_color(scope).to_string()),
                values,
            });
        }
    }

    // Também popula `items` com o somatório por categoria para compatibilidade visual
    let grand: usize = ranked_keys.iter().map(|(_, t)| *t).sum();
    let items: Vec<ChartItem> = ranked_keys
        .iter()
        .enumerate()
        .map(|(idx, (_, total))| ChartItem {
            label: categories[idx].clone(),
            count: *total,
            secondary_value: None,
            formatted_value: None,
            percentage: if grand > 0 {
                ((*total as f64 / grand as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
        })
        .collect();

    let image_data_url = if !categories.is_empty() && !series.is_empty() {
        Some(generate_cross_tab_svg_infographic(
            title,
            subtitle.as_deref().unwrap_or("Cruzamento comparativo entre abas"),
            &categories,
            &series,
        ))
    } else {
        None
    };

    Ok(GeneratedChartPayload {
        title: title.to_string(),
        subtitle,
        kind: "grouped_bar".to_string(),
        entity: "global".to_string(),
        group_by: dim.clone(),
        metric: "count".to_string(),
        metric_field: None,
        filter_spec: FilterSpec::default(),
        items,
        image_data_url,
        source_scopes: scopes,
        cross_dimension: Some(dim),
        categories,
        series,
    })
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Gera um infográfico SVG (embutido como data URL) para gráficos comparativos multi-série entre abas.
pub fn generate_cross_tab_svg_infographic(
    title: &str,
    subtitle: &str,
    categories: &[String],
    series: &[CrossTabSeries],
) -> String {
    let width = 880usize;
    let row_height = (series.len().max(1) * 20) + 28;
    let header_h = 110usize;
    let footer_h = 46usize;
    let height = header_h + categories.len().max(1) * row_height + footer_h;

    let max_val = series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .max()
        .unwrap_or(1)
        .max(1);

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\
         <rect width=\"100%\" height=\"100%\" rx=\"16\" fill=\"#ffffff\"/>\
         <rect x=\"0\" y=\"0\" width=\"{width}\" height=\"76\" rx=\"16\" fill=\"#0f172a\"/>\
         <text x=\"28\" y=\"34\" font-family=\"Inter, Arial, sans-serif\" font-size=\"20\" font-weight=\"700\" fill=\"#ffffff\">{}</text>\
         <text x=\"28\" y=\"56\" font-family=\"Inter, Arial, sans-serif\" font-size=\"12\" fill=\"#cbd5e1\">{}</text>",
        escape_xml(title),
        escape_xml(subtitle)
    );

    // Legenda de abas
    let mut lx = 28usize;
    for s in series {
        let color = s.color.as_deref().unwrap_or("#2563eb");
        svg.push_str(&format!(
            "<rect x=\"{lx}\" y=\"86\" width=\"12\" height=\"12\" rx=\"3\" fill=\"{color}\"/>\
             <text x=\"{}\" y=\"96\" font-family=\"Inter, Arial, sans-serif\" font-size=\"12\" font-weight=\"600\" fill=\"#334155\">{}</text>",
            lx + 18,
            escape_xml(&s.label)
        ));
        lx += 36 + s.label.len() * 8;
    }

    let bar_x = 220usize;
    let max_bar_w = 560usize;

    for (c_idx, cat) in categories.iter().enumerate() {
        let y0 = header_h + c_idx * row_height;
        let short_cat: String = cat.chars().take(26).collect();
        svg.push_str(&format!(
            "<text x=\"28\" y=\"{}\" font-family=\"Inter, Arial, sans-serif\" font-size=\"13\" font-weight=\"600\" fill=\"#1e293b\">{}</text>",
            y0 + 18,
            escape_xml(&short_cat)
        ));

        for (s_idx, s) in series.iter().enumerate() {
            let val = s.values.get(c_idx).copied().unwrap_or(0);
            let bw = ((val as f64 / max_val as f64) * max_bar_w as f64).round() as usize;
            let by = y0 + 6 + s_idx * 20;
            let color = s.color.as_deref().unwrap_or("#2563eb");
            svg.push_str(&format!(
                "<rect x=\"{bar_x}\" y=\"{by}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"{color}\"/>\
                 <text x=\"{}\" y=\"{}\" font-family=\"Inter, Arial, sans-serif\" font-size=\"11\" font-weight=\"600\" fill=\"#334155\">{val}</text>",
                bw.max(if val > 0 { 4 } else { 0 }),
                bar_x + bw + 8,
                by + 11
            ));
        }
    }

    svg.push_str(&format!(
        "<text x=\"28\" y=\"{}\" font-family=\"Inter, Arial, sans-serif\" font-size=\"11\" fill=\"#94a3b8\">ResearchHub • IA Global (Cruzamento Multi-Aba Local)</text></svg>",
        height - 16
    ));

    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    format!("data:image/svg+xml;base64,{b64}")
}

/// Persiste um gráfico na galeria `global_pinned_charts` da 6ª aba.
pub fn pin_global_chart(
    conn: &Connection,
    input: &PinGlobalChartInput,
) -> Result<GlobalPinnedChartRecord, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation("O título do gráfico não pode ficar vazio.".into()));
    }
    let scopes_json = serde_json::to_string(&input.source_scopes)?;
    let chart_json = serde_json::to_string(&input.chart)?;
    let kind = if input.kind.trim().is_empty() {
        "grouped_bar"
    } else {
        input.kind.trim()
    };

    conn.execute(
        "INSERT INTO global_pinned_charts (title, subtitle, kind, source_scopes, cross_dimension, chart_json, image_data_url) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            title,
            input.subtitle,
            kind,
            scopes_json,
            input.cross_dimension,
            chart_json,
            input.image_data_url
        ],
    )?;

    let id = conn.last_insert_rowid();
    let created_at: String = conn
        .query_row(
            "SELECT created_at FROM global_pinned_charts WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .unwrap_or_default();

    Ok(GlobalPinnedChartRecord {
        id,
        title: title.to_string(),
        subtitle: input.subtitle.clone(),
        kind: kind.to_string(),
        source_scopes: input.source_scopes.clone(),
        cross_dimension: input.cross_dimension.clone(),
        chart: input.chart.clone(),
        image_data_url: input.image_data_url.clone(),
        created_at,
    })
}

/// Lista todos os gráficos fixados na 6ª aba (mais recentes primeiro).
pub fn list_global_pinned_charts(conn: &Connection) -> Result<Vec<GlobalPinnedChartRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, subtitle, kind, source_scopes, cross_dimension, chart_json, image_data_url, created_at \
         FROM global_pinned_charts ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        let scopes_raw: String = r.get(4)?;
        let chart_raw: String = r.get(6)?;
        let source_scopes: Vec<String> = serde_json::from_str(&scopes_raw).unwrap_or_default();
        let chart: GeneratedChartPayload = serde_json::from_str(&chart_raw).unwrap_or_else(|_| {
            GeneratedChartPayload {
                title: r.get::<_, String>(1).unwrap_or_default(),
                subtitle: None,
                kind: "bar".to_string(),
                entity: "global".to_string(),
                group_by: String::new(),
                metric: "count".to_string(),
                metric_field: None,
                filter_spec: FilterSpec::default(),
                items: Vec::new(),
                image_data_url: None,
                source_scopes: Vec::new(),
                cross_dimension: None,
                categories: Vec::new(),
                series: Vec::new(),
            }
        });
        Ok(GlobalPinnedChartRecord {
            id: r.get(0)?,
            title: r.get(1)?,
            subtitle: r.get(2)?,
            kind: r.get(3)?,
            source_scopes,
            cross_dimension: r.get(5)?,
            chart,
            image_data_url: r.get(7)?,
            created_at: r.get(8)?,
        })
    })?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Remove um gráfico fixado da 6ª aba pelo ID.
pub fn delete_global_pinned_chart(conn: &Connection, id: i64) -> Result<(), AppError> {
    let affected = conn.execute("DELETE FROM global_pinned_charts WHERE id = ?1", params![id])?;
    if affected == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn overview_global_reporta_5_abas_e_totais_reais() {
        let conn = open_in_memory().unwrap();
        let empty = get_global_workspaces_overview(&conn).unwrap();
        assert_eq!(empty.workspaces.len(), 5);
        assert_eq!(empty.active_count, 0);
        assert_eq!(empty.total_records, 0);

        conn.execute("INSERT INTO hv2_campuses (id, name) VALUES (1, 'Serra')", []).unwrap();
        conn.execute("INSERT INTO hv2_researchers (id, name, campus) VALUES (1, 'Ana', 'Serra')", []).unwrap();
        conn.execute(
            "INSERT INTO src_acoes (acao_id, raw_json, titulo, campus, tipo) VALUES ('a1', '{\"ano\":2025}', 'Extensão 1', 'Serra', 'Curso')",
            [],
        )
        .unwrap();

        let ov = get_global_workspaces_overview(&conn).unwrap();
        assert_eq!(ov.active_count, 2);
        assert!(ov.total_records >= 3);
        let hv2 = ov.workspaces.iter().find(|w| w.scope == "horizon-v2").unwrap();
        let src = ov.workspaces.iter().find(|w| w.scope == "src").unwrap();
        assert!(hv2.active);
        assert!(src.active);
    }

    #[test]
    fn prompt_global_protege_pii_de_src_e_valida_escopos() {
        let conn = open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO src_acoes (acao_id, raw_json, titulo, campus, tipo) VALUES ('a1', '{\"ano\":2025}', 'Projeto Social', 'Serra', 'Projeto')",
            [],
        )
        .unwrap();
        let acao_row_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO src_participacoes (acao_row_id, ord, tipo, nome, raw_json) VALUES (?1, 1, 'Bolsista', 'Maria Sigilosa', '{\"cpf\":\"123.456.789-00\",\"email\":\"maria.privada@example.com\"}')",
            params![acao_row_id],
        )
        .unwrap();

        let prompt = build_global_system_prompt(&conn, &["horizon-v2".into(), "src".into()]).unwrap();
        assert!(prompt.contains("Horizon"));
        assert!(prompt.contains("SRC"));
        assert!(!prompt.contains("123.456.789-00"));
        assert!(!prompt.contains("maria.privada@example.com"));
        assert!(!prompt.contains("Maria Sigilosa"));

        assert!(normalize_selected_scopes(&["aba-inexistente".into()]).is_err());
    }

    #[test]
    fn cruzamento_por_campus_normaliza_acentos_e_gera_grafico_multi_serie_e_crud_pinned() {
        let conn = open_in_memory().unwrap();
        conn.execute("INSERT INTO hv2_campuses (id, name) VALUES (1, 'Vitória'), (2, 'Serra')", []).unwrap();
        conn.execute("INSERT INTO hv2_researchers (id, name, campus) VALUES (1, 'P1', 'Vitória'), (2, 'P2', 'Serra'), (3, 'P3', 'Serra')", []).unwrap();
        conn.execute(
            "INSERT INTO src_acoes (acao_id, raw_json, titulo, campus, tipo) VALUES \
             ('s1', '{\"ano\":2025}', 'Ação 1', 'vitoria', 'Curso'), \
             ('s2', '{\"ano\":2025}', 'Ação 2', 'SERRA', 'Projeto')",
            [],
        )
        .unwrap();

        let chart = evaluate_cross_tab_chart(
            &conn,
            "Horizon vs SRC por Campus",
            Some("Cruzamento normalizado".into()),
            "campus",
            &["horizon-v2".into(), "src".into()],
        )
        .unwrap();

        assert_eq!(chart.kind, "grouped_bar");
        assert_eq!(chart.categories.len(), 2);
        assert_eq!(chart.series.len(), 2);
        assert!(chart.image_data_url.as_deref().unwrap_or("").starts_with("data:image/svg+xml;base64,"));

        // CRUD global_pinned_charts
        let pinned = pin_global_chart(
            &conn,
            &PinGlobalChartInput {
                title: chart.title.clone(),
                subtitle: chart.subtitle.clone(),
                kind: chart.kind.clone(),
                source_scopes: chart.source_scopes.clone(),
                cross_dimension: chart.cross_dimension.clone(),
                chart: chart.clone(),
                image_data_url: chart.image_data_url.clone(),
            },
        )
        .unwrap();

        let listed = list_global_pinned_charts(&conn).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, pinned.id);

        delete_global_pinned_chart(&conn, pinned.id).unwrap();
        assert!(list_global_pinned_charts(&conn).unwrap().is_empty());
    }
}
