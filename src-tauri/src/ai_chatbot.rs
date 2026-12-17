//! ai_chatbot.rs — Motor do Agente de IA Chatbot (Gemini) nas 5 abas.
//!
//! Lida com a persistência de histórico por escopo (`ai_chat_messages`),
//! extração de contexto analítico com anonimização de PII, chamada à API Gemini
//! e geração híbrida de gráficos e infográficos visuais em PNG/SVG.

use crate::analytics::{ChartItem, FilterSpec};
use crate::error::AppError;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

pub const VALID_SCOPES: &[&str] = &[
    "horizon-v2",
    "horizon",
    "src",
    "egressos",
    "egressos-dados",
    "global",
];

pub fn validate_scope(scope: &str) -> Result<(), AppError> {
    if VALID_SCOPES.contains(&scope) {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "Escopo de IA inválido: '{scope}'. Válidos: {:?}",
            VALID_SCOPES
        )))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct CrossTabSeries {
    pub scope: String,
    pub label: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub values: Vec<usize>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GeneratedChartPayload {
    pub title: String,
    pub subtitle: Option<String>,
    pub kind: String,
    pub entity: String,
    pub group_by: String,
    pub metric: String,
    pub metric_field: Option<String>,
    #[serde(default)]
    pub filter_spec: FilterSpec,
    #[serde(default)]
    pub items: Vec<ChartItem>,
    #[serde(default)]
    pub image_data_url: Option<String>,
    #[serde(default)]
    pub source_scopes: Vec<String>,
    #[serde(default)]
    pub cross_dimension: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub series: Vec<CrossTabSeries>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AiChatMessageRecord {
    pub id: i64,
    pub scope: String,
    pub role: String,
    pub content: String,
    pub charts: Vec<GeneratedChartPayload>,
    pub image_data_url: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AskAiChatbotInput {
    pub scope: String,
    pub message: String,
    #[serde(default)]
    pub generate_image: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct WorkspaceAiContext {
    pub scope: String,
    pub project_name: String,
    pub total_records: i64,
    pub table_counts: Vec<(String, i64)>,
    pub available_entities: Vec<String>,
    pub summary_notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GeminiStructuredAnswer {
    pub answer_markdown: String,
    #[serde(default)]
    pub charts: Vec<GeminiChartProposal>,
    #[serde(default)]
    pub image_prompt: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct GeminiChartItemProposal {
    #[serde(default, alias = "name", alias = "rotulo", alias = "categoria")]
    pub label: String,
    #[serde(default, alias = "value", alias = "total", alias = "quantidade", alias = "qtd")]
    pub count: serde_json::Value,
    #[serde(default)]
    pub secondary_value: Option<f64>,
    #[serde(default)]
    pub formatted_value: Option<String>,
    #[serde(default, alias = "percent", alias = "percentual")]
    pub percentage: Option<f64>,
}

pub fn parse_localized_number_rust(raw: &str) -> f64 {
    let mut s = raw.trim().to_string();
    s.retain(|c| c.is_ascii_digit() || c == '.' || c == ',' || c == '-');
    if s.is_empty() {
        return 0.0;
    }
    if s.contains('.') && s.contains(',') {
        s = s.replace('.', "").replace(',', ".");
    } else if s.contains(',') {
        s = s.replace(',', ".");
    } else {
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() > 1 && parts.iter().skip(1).all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit())) {
            s = s.replace('.', "");
        }
    }
    s.parse::<f64>().unwrap_or(0.0)
}

impl GeminiChartItemProposal {
    pub fn to_chart_item(&self) -> ChartItem {
        let count = match &self.count {
            serde_json::Value::Number(n) => {
                if let Some(u) = n.as_u64() {
                    u as usize
                } else if let Some(f) = n.as_f64() {
                    f.round().max(0.0) as usize
                } else {
                    0
                }
            }
            serde_json::Value::String(s) => parse_localized_number_rust(s).round().max(0.0) as usize,
            _ => 0,
        };
        ChartItem {
            label: if self.label.is_empty() { "Item".to_string() } else { self.label.clone() },
            count,
            secondary_value: self.secondary_value,
            formatted_value: self.formatted_value.clone(),
            percentage: self.percentage.unwrap_or(0.0),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct GeminiChartProposal {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default = "default_chart_kind")]
    pub kind: String,
    #[serde(default)]
    pub entity: String,
    #[serde(default)]
    pub group_by: String,
    #[serde(default = "default_metric")]
    pub metric: String,
    #[serde(default)]
    pub metric_field: Option<String>,
    #[serde(default)]
    pub items: Vec<GeminiChartItemProposal>,
    #[serde(default)]
    pub source_scopes: Vec<String>,
    #[serde(default)]
    pub cross_dimension: Option<String>,
}

/// Constrói o prompt de sistema analítico para uma das 5 abas individuais,
/// reutilizado por todos os provedores de IA (SEP-043).
pub fn build_system_prompt_for_workspace(ctx: &WorkspaceAiContext) -> String {
    format!(
        "Você é o assistente inteligente de IA analítica de dados do ResearchHub (Portal do Professor IFES Serra).
Você está respondendo perguntas sobre a aba ativa '{scope}' ({proj}).
Total de registros no banco: {total}.
Tabelas e contagens locais: {counts:?}.
Esquema e entidades disponíveis: {notes:?}.

DIRETRIZES FUNDAMENTAIS DE RESPOSTA:
1. Responda SEMPRE em português claro, profissional e estruturado com Markdown.
2. Formate SEMPRE tabelas comparativas e resumos em tabelas Markdown com colunas (ex: '| Categoria | Quantidade | Percentual |') para facilitar a leitura.
3. ANÁLISE INTEGRADA DE MÚLTIPLAS TABELAS:
   - Se a sua resposta contiver mais de uma tabela, analise, comente e correlacione TODAS as tabelas geradas.
4. GERAÇÃO DE IMAGENS E GRÁFICOS:
   - SEMPRE QUE O USUÁRIO SOLICITAR 'imagem', 'img', 'infográfico', 'gráfico', 'tabela' ou pedir dados quantitativos ou visuais:
     Inclua pelo menos 1 gráfico no array 'charts' com os rótulos e contagens numéricas exatas em 'items'.
5. NUNCA exponha dados sensíveis como CPFs ou e-mails pessoais.
6. Retorne SEMPRE a resposta estritamente em formato JSON válido:
{{
  \"answer_markdown\": \"sua resposta completa em markdown, incluindo tabelas com pipes |...\",
  \"charts\": [
    {{
      \"title\": \"Título Descritivo do Gráfico\",
      \"subtitle\": \"Subtítulo ou filtro aplicado\",
      \"kind\": \"bar\",
      \"entity\": \"initiatives\",
      \"group_by\": \"campus\",
      \"metric\": \"count\",
      \"items\": [
        {{ \"label\": \"Categoria A\", \"count\": 45 }},
        {{ \"label\": \"Categoria B\", \"count\": 30 }}
      ]
    }}
  ]
}}",
        scope = ctx.scope,
        proj = ctx.project_name,
        total = ctx.total_records,
        counts = ctx.table_counts,
        notes = ctx.summary_notes
    )
}

/// Extrai `answer_markdown` e `charts` de uma resposta JSON (pura ou cercada por bloco ```json),
/// com fallback gracioso para texto Markdown puro quando modelos menores não retornam JSON estrito.
pub fn parse_structured_ai_response(raw: &str) -> (String, Vec<GeminiChartProposal>) {
    let trimmed = raw.trim();
    let candidate = if let Some(start) = trimmed.find("```json") {
        let rest = &trimmed[start + 7..];
        rest.find("```").map(|end| rest[..end].trim()).unwrap_or(trimmed)
    } else if let Some(start) = trimmed.find("```") {
        let rest = &trimmed[start + 3..];
        rest.find("```").map(|end| rest[..end].trim()).unwrap_or(trimmed)
    } else if let (Some(first), Some(last)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if last > first {
            &trimmed[first..=last]
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    if let Ok(parsed) = serde_json::from_str::<GeminiStructuredAnswer>(candidate) {
        if !parsed.answer_markdown.trim().is_empty() || !parsed.charts.is_empty() {
            return (parsed.answer_markdown, parsed.charts);
        }
    }

    (trimmed.to_string(), Vec::new())
}

fn default_chart_kind() -> String {
    "bar".to_string()
}

fn default_metric() -> String {
    "count".to_string()
}

pub fn build_workspace_context(
    conn: &Connection,
    scope: &str,
    _user_query: &str,
) -> Result<WorkspaceAiContext, AppError> {
    validate_scope(scope)?;

    let mut ctx = WorkspaceAiContext {
        scope: scope.to_string(),
        ..Default::default()
    };

    match scope {
        "horizon-v2" => {
            ctx.project_name = "Horizon (v2)".to_string();
            let tables = [
                ("hv2_researchers", "Pesquisadores"),
                ("hv2_articles", "Artigos"),
                ("hv2_groups", "Grupos de Pesquisa"),
                ("hv2_initiatives", "Iniciativas / Projetos"),
                ("hv2_advisorships", "Orientações"),
                ("hv2_awards", "Prêmios"),
                ("hv2_students", "Estudantes"),
                ("hv2_campuses", "Campi"),
                ("hv2_organizations", "Organizações"),
                ("hv2_fellowships", "Bolsas"),
                ("hv2_proficiencies", "Proficiências"),
                ("hv2_professional_activities", "Atividades Profissionais"),
                ("hv2_knowledge_areas", "Áreas do Conhecimento"),
                ("hv2_languages", "Idiomas"),
                ("hv2_research_productions", "Produções de Pesquisa"),
            ];
            let mut total = 0i64;
            for (tbl, label) in tables {
                let count: i64 = conn
                    .query_row(&format!("SELECT COUNT(*) FROM {tbl}"), [], |r| r.get(0))
                    .unwrap_or(0);
                total += count;
                ctx.table_counts.push((label.to_string(), count));
                ctx.available_entities.push(tbl.to_string());
            }
            ctx.total_records = total;
            ctx.summary_notes.push(format!(
                "Base Horizon v2 com {} entidades acadêmicas e total de {} registros. Entidades e colunas recomendadas para gráficos:\n\
                - initiatives: agrupar por 'campus', 'tipo', 'natureza', 'ano'\n\
                - articles: agrupar por 'ano', 'campus', 'qualis'\n\
                - researchers: agrupar por 'campus', 'titulacao'\n\
                - fellowships: agrupar por 'modalidade', 'campus'\n\
                - groups: agrupar por 'campus', 'area'\n\
                - campuses: agrupar por 'name'",
                tables.len(),
                total
            ));

            // Agregações reais para enriquecer o contexto analítico
            if let Ok(mut stmt) = conn.prepare("SELECT campus, COUNT(*) FROM hv2_initiatives WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5") {
                if let Ok(rows) = stmt.query_map([], |r| Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    let items: Vec<String> = rows.filter_map(|r| r.ok()).collect();
                    if !items.is_empty() {
                        ctx.summary_notes.push(format!("Dados Reais - Top campi em Iniciativas: {}", items.join(", ")));
                    }
                }
            }
            if let Ok(mut stmt) = conn.prepare("SELECT campus, COUNT(*) FROM hv2_articles WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5") {
                if let Ok(rows) = stmt.query_map([], |r| Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    let items: Vec<String> = rows.filter_map(|r| r.ok()).collect();
                    if !items.is_empty() {
                        ctx.summary_notes.push(format!("Dados Reais - Top campi em Artigos: {}", items.join(", ")));
                    }
                }
            }
            if let Ok(mut stmt) = conn.prepare("SELECT campus, COUNT(*) FROM hv2_researchers WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5") {
                if let Ok(rows) = stmt.query_map([], |r| Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    let items: Vec<String> = rows.filter_map(|r| r.ok()).collect();
                    if !items.is_empty() {
                        ctx.summary_notes.push(format!("Dados Reais - Top campi em Pesquisadores: {}", items.join(", ")));
                    }
                }
            }
        }
        "horizon" => {
            ctx.project_name = "Horizon Legacy".to_string();
            let tables = [
                ("researchers", "Pesquisadores"),
                ("articles", "Artigos"),
                ("research_groups", "Grupos de Pesquisa"),
                ("initiatives", "Iniciativas / Projetos"),
                ("advisorships", "Orientações"),
                ("awards", "Prêmios"),
                ("students", "Estudantes"),
                ("campuses", "Campi"),
                ("organizations", "Organizações"),
                ("fellowships", "Bolsas"),
                ("proficiencies", "Proficiências"),
                ("professional_activities", "Atividades Profissionais"),
                ("knowledge_areas", "Áreas do Conhecimento"),
                ("languages", "Idiomas"),
                ("research_productions", "Produções de Pesquisa"),
            ];
            let mut total = 0i64;
            for (tbl, label) in tables {
                let count: i64 = conn
                    .query_row(&format!("SELECT COUNT(*) FROM {tbl}"), [], |r| r.get(0))
                    .unwrap_or(0);
                total += count;
                ctx.table_counts.push((label.to_string(), count));
                ctx.available_entities.push(tbl.to_string());
            }
            ctx.total_records = total;
            ctx.summary_notes.push(format!(
                "Base Horizon Legacy com total de {} registros. Entidades e colunas recomendadas para gráficos:\n\
                - initiatives: agrupar por 'campus', 'tipo', 'natureza', 'ano'\n\
                - articles: agrupar por 'ano', 'campus', 'qualis'\n\
                - researchers: agrupar por 'campus', 'titulacao'\n\
                - fellowships: agrupar por 'modalidade', 'campus'\n\
                - groups: agrupar por 'campus', 'area'\n\
                - campuses: agrupar por 'name'",
                total
            ));

            if let Ok(mut stmt) = conn.prepare("SELECT campus, COUNT(*) FROM initiatives WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5") {
                if let Ok(rows) = stmt.query_map([], |r| Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    let items: Vec<String> = rows.filter_map(|r| r.ok()).collect();
                    if !items.is_empty() {
                        ctx.summary_notes.push(format!("Dados Reais - Top campi em Iniciativas: {}", items.join(", ")));
                    }
                }
            }
            if let Ok(mut stmt) = conn.prepare("SELECT campus, COUNT(*) FROM articles WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5") {
                if let Ok(rows) = stmt.query_map([], |r| Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    let items: Vec<String> = rows.filter_map(|r| r.ok()).collect();
                    if !items.is_empty() {
                        ctx.summary_notes.push(format!("Dados Reais - Top campi em Artigos: {}", items.join(", ")));
                    }
                }
            }
            if let Ok(mut stmt) = conn.prepare("SELECT campus, COUNT(*) FROM researchers WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5") {
                if let Ok(rows) = stmt.query_map([], |r| Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                    let items: Vec<String> = rows.filter_map(|r| r.ok()).collect();
                    if !items.is_empty() {
                        ctx.summary_notes.push(format!("Dados Reais - Top campi em Pesquisadores: {}", items.join(", ")));
                    }
                }
            }
        }
        "src" => {
            ctx.project_name = "SRC (Curadoria de Extensão)".to_string();
            let count_acoes: i64 = conn
                .query_row("SELECT COUNT(*) FROM src_acoes", [], |r| r.get(0))
                .unwrap_or(0);
            let count_part: i64 = conn
                .query_row("SELECT COUNT(*) FROM src_participacoes", [], |r| r.get(0))
                .unwrap_or(0);

            ctx.total_records = count_acoes + count_part;
            ctx.table_counts.push(("Ações de Extensão".to_string(), count_acoes));
            ctx.table_counts.push(("Participações em Ações".to_string(), count_part));
            ctx.available_entities.push("acoes".to_string());
            ctx.available_entities.push("participacoes".to_string());
            ctx.summary_notes.push(
                "Entidades e colunas para gráficos no SRC: 'acoes' (agrupar por 'campus', 'natureza', 'tipo'), 'participacoes' (agrupar por 'tipo').".to_string()
            );

            // Agregações anonimizadas por campus e natureza (sem dados individuais de pessoas)
            let mut stmt = conn.prepare(
                "SELECT campus, COUNT(*) FROM src_acoes WHERE campus IS NOT NULL AND campus != '' GROUP BY campus ORDER BY 2 DESC LIMIT 5",
            )?;
            let campus_counts: Vec<String> = stmt
                .query_map([], |r| {
                    Ok(format!(
                        "{}: {}",
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?
                    ))
                })?
                .filter_map(|r| r.ok())
                .collect();

            if !campus_counts.is_empty() {
                ctx.summary_notes.push(format!(
                    "Top campi em ações: {}",
                    campus_counts.join(", ")
                ));
            }
        }
        "egressos" => {
            ctx.project_name = "Egressos".to_string();
            let count_files: i64 = conn
                .query_row("SELECT COUNT(*) FROM egressos_files", [], |r| r.get(0))
                .unwrap_or(0);
            let count_rows: i64 = conn
                .query_row("SELECT COUNT(*) FROM egressos_rows", [], |r| r.get(0))
                .unwrap_or(0);

            ctx.total_records = count_rows;
            ctx.table_counts.push(("Arquivos Egressos".to_string(), count_files));
            ctx.table_counts.push(("Registros de Egressos".to_string(), count_rows));
            ctx.available_entities.push("egressos_rows".to_string());
        }
        "egressos-dados" => {
            ctx.project_name = "Egressos — Dados".to_string();
            let count_files: i64 = conn
                .query_row("SELECT COUNT(*) FROM egressos_dados_files", [], |r| r.get(0))
                .unwrap_or(0);
            let count_rows: i64 = conn
                .query_row("SELECT COUNT(*) FROM egressos_dados_rows", [], |r| r.get(0))
                .unwrap_or(0);

            ctx.total_records = count_rows;
            ctx.table_counts.push(("Tabelas / Arquivos".to_string(), count_files));
            ctx.table_counts.push(("Total de Linhas Carregadas".to_string(), count_rows));
            ctx.available_entities.push("egressos_dados_rows".to_string());
        }
        _ => {}
    }

    Ok(ctx)
}

/// Gera imagem vetorial SVG de infográfico embutida como Data URL base64,
/// com suporte nativo tanto para barras horizontais quanto para gráficos circulares em rosca (donut / pie).
pub fn generate_svg_infographic(
    title: &str,
    subtitle: Option<&str>,
    items: &[ChartItem],
    kind: &str,
) -> String {
    use base64::Engine;
    let sub = subtitle.unwrap_or("ResearchHub Academic Analytics");

    let colors = [
        "#2563eb", "#3b82f6", "#60a5fa", "#0ea5e9", "#06b6d4", "#10b981", "#8b5cf6", "#f59e0b",
    ];

    let kind_lower = kind.to_lowercase();
    let title_lower = title.to_lowercase();
    let is_circular = kind_lower.contains("pie")
        || kind_lower.contains("donut")
        || kind_lower.contains("doughnut")
        || kind_lower.contains("pizza")
        || kind_lower.contains("rosca")
        || kind_lower.contains("roda")
        || kind_lower.contains("circular")
        || title_lower.contains("rosca")
        || title_lower.contains("doughnut")
        || title_lower.contains("donut")
        || title_lower.contains("pizza")
        || title_lower.contains("roda");

    let is_donut = !kind_lower.contains("pie") && !title_lower.contains("pie") && !kind_lower.contains("pizza");

    let total_count: usize = items.iter().map(|i| i.count).sum();
    let safe_total = if total_count == 0 { 1 } else { total_count };

    let (content_svg, total_height) = if is_circular {
        let count = items.len().min(8);
        let cx = 175.0f64;
        let cy = 230.0f64;
        let r = 105.0f64;
        let inner_r = 52.0f64;

        let mut current_angle = -std::f64::consts::FRAC_PI_2;
        let mut slices_svg = String::new();

        for (idx, item) in items.iter().take(8).enumerate() {
            let fraction = item.count as f64 / safe_total as f64;
            let slice_angle = fraction * 2.0 * std::f64::consts::PI;
            let end_angle = current_angle + slice_angle;

            let x1 = cx + r * current_angle.cos();
            let y1 = cy + r * current_angle.sin();
            let x2 = cx + r * end_angle.cos();
            let y2 = cy + r * end_angle.sin();
            let large_arc = if slice_angle > std::f64::consts::PI { 1 } else { 0 };
            let color = colors[idx % colors.len()];

            slices_svg.push_str(&format!(
                r##"<path d="M {:.1} {:.1} L {:.1} {:.1} A {:.1} {:.1} 0 {} 1 {:.1} {:.1} Z" fill="{}" stroke="#ffffff" stroke-width="2"/>"##,
                cx, cy, x1, y1, r, r, large_arc, x2, y2, color
            ));

            current_angle = end_angle;
        }

        let donut_hole = if is_donut {
            format!(
                r##"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="#ffffff"/>
                <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="sans-serif" font-size="15" font-weight="bold" fill="#0f172a">{}</text>
                <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="sans-serif" font-size="11" fill="#64748b">total</text>"##,
                cx, cy, inner_r,
                cx, cy - 3.0, total_count,
                cx, cy + 13.0
            )
        } else {
            String::new()
        };

        let mut legend_svg = String::new();
        for (idx, item) in items.iter().take(8).enumerate() {
            let y = 130 + idx * 34;
            let color = colors[idx % colors.len()];
            let label = if item.label.len() > 24 {
                format!("{}…", &item.label[..22])
            } else {
                item.label.clone()
            };
            let val_text = item.formatted_value.clone().unwrap_or_else(|| item.count.to_string());

            legend_svg.push_str(&format!(
                r##"<rect x="330" y="{}" width="14" height="14" rx="3" fill="{}"/>
                <text x="354" y="{}" font-family="sans-serif" font-size="13" font-weight="500" fill="#334155">{}</text>
                <text x="720" y="{}" text-anchor="end" font-family="sans-serif" font-size="12" font-weight="bold" fill="#0f172a">{} ({:.1}%)</text>"##,
                y, color,
                y + 12, html_escape(&label),
                y + 12, val_text, item.percentage
            ));
        }

        let h = (140 + count * 36 + 60).max(380);
        (format!("{slices_svg}{donut_hole}{legend_svg}"), h)
    } else {
        let max_count = items.iter().map(|i| i.count).max().unwrap_or(1).max(1);
        let count = items.len().min(8);
        let mut bars = String::new();

        for (idx, item) in items.iter().take(8).enumerate() {
            let y = 100 + idx * 42;
            let color = colors[idx % colors.len()];
            let width = ((item.count as f64 / max_count as f64) * 350.0).max(12.0) as usize;
            let label = if item.label.len() > 26 {
                format!("{}…", &item.label[..24])
            } else {
                item.label.clone()
            };
            let val_text = item
                .formatted_value
                .clone()
                .unwrap_or_else(|| item.count.to_string());

            bars.push_str(&format!(
                r##"<text x="36" y="{}" font-family="sans-serif" font-size="13" font-weight="500" fill="#334155">{}</text>
                <rect x="230" y="{}" width="{}" height="20" rx="4" fill="{}" />
                <text x="{}" y="{}" font-family="sans-serif" font-size="12" font-weight="bold" fill="#0f172a">{} ({:.1}%)</text>"##,
                y + 15,
                html_escape(&label),
                y,
                width,
                color,
                242 + width,
                y + 15,
                val_text,
                item.percentage
            ));
        }
        let h = (120 + count * 42 + 48).max(300);
        (bars, h)
    };

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="760" height="{}" viewBox="0 0 760 {}" style="background:#ffffff;border-radius:12px;">
        <rect width="760" height="{}" rx="12" fill="#ffffff" stroke="#e2e8f0" stroke-width="2"/>
        <rect x="0" y="0" width="760" height="74" rx="12" fill="#f8fafc" />
        <text x="36" y="36" font-family="sans-serif" font-size="18" font-weight="bold" fill="#0f172a">{}</text>
        <text x="36" y="58" font-family="sans-serif" font-size="12" fill="#64748b">{}</text>
        {}
        <line x1="36" y1="{}" x2="724" y2="{}" stroke="#f1f5f9" stroke-width="1"/>
        <text x="36" y="{}" font-family="sans-serif" font-size="11" fill="#94a3b8">Portal do Professor IFES Serra • ResearchHub Gemini AI</text>
        </svg>"##,
        total_height,
        total_height,
        total_height,
        html_escape(title),
        html_escape(sub),
        content_svg,
        total_height - 32,
        total_height - 32,
        total_height - 14
    );

    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    format!("data:image/svg+xml;base64,{b64}")
}

/// Gera um infográfico consolidado contendo múltiplos gráficos (2 ou 3) em um painel unificado.
pub fn generate_multi_chart_infographic(charts: &[GeneratedChartPayload]) -> String {
    use base64::Engine;
    let colors = [
        "#2563eb", "#3b82f6", "#60a5fa", "#0ea5e9", "#06b6d4", "#10b981", "#8b5cf6",
    ];

    let mut sections_svg = String::new();
    let mut current_y = 86;

    for (c_idx, chart) in charts.iter().take(3).enumerate() {
        let max_count = chart.items.iter().map(|i| i.count).max().unwrap_or(1).max(1);
        let sub = chart.subtitle.as_deref().unwrap_or("");

        sections_svg.push_str(&format!(
            r##"<rect x="24" y="{}" width="792" height="28" rx="6" fill="#f1f5f9" />
            <text x="36" y="{}" font-family="sans-serif" font-size="13" font-weight="bold" fill="#0f172a">📊 {}. {}</text>
            <text x="790" y="{}" text-anchor="end" font-family="sans-serif" font-size="11" fill="#64748b">{}</text>"##,
            current_y,
            current_y + 19,
            c_idx + 1,
            html_escape(&chart.title),
            current_y + 19,
            html_escape(sub)
        ));
        current_y += 36;

        for (i_idx, item) in chart.items.iter().take(5).enumerate() {
            let y = current_y + i_idx * 30;
            let color = colors[(c_idx * 2 + i_idx) % colors.len()];
            let width = ((item.count as f64 / max_count as f64) * 350.0).max(10.0) as usize;
            let label = if item.label.len() > 25 {
                format!("{}…", &item.label[..23])
            } else {
                item.label.clone()
            };
            let val_text = item
                .formatted_value
                .clone()
                .unwrap_or_else(|| item.count.to_string());

            sections_svg.push_str(&format!(
                r##"<text x="36" y="{}" font-family="sans-serif" font-size="12" font-weight="500" fill="#334155">{}</text>
                <rect x="240" y="{}" width="{}" height="18" rx="4" fill="{}" />
                <text x="{}" y="{}" font-family="sans-serif" font-size="11" font-weight="bold" fill="#0f172a">{} ({:.1}%)</text>"##,
                y + 14,
                html_escape(&label),
                y,
                width,
                color,
                248 + width,
                y + 14,
                val_text,
                item.percentage
            ));
        }

        let items_len = chart.items.len().min(5);
        current_y += items_len * 30 + 16;
    }

    let total_height = current_y + 44;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="840" height="{}" viewBox="0 0 840 {}" style="background:#ffffff;border-radius:12px;">
        <rect width="840" height="{}" rx="12" fill="#ffffff" stroke="#cbd5e1" stroke-width="1.5"/>
        <rect x="0" y="0" width="840" height="66" rx="12" fill="#f8fafc" />
        <text x="36" y="34" font-family="sans-serif" font-size="16" font-weight="bold" fill="#0f172a">Painel Analítico de Indicadores • ResearchHub</text>
        <text x="36" y="52" font-family="sans-serif" font-size="12" fill="#64748b">Análise comparativa integrada com dados do IFES Serra</text>
        {}
        <line x1="24" y1="{}" x2="816" y2="{}" stroke="#f1f5f9" stroke-width="1"/>
        <text x="36" y="{}" font-family="sans-serif" font-size="11" fill="#94a3b8">Portal do Professor IFES Serra • Gerado por Gemini IA</text>
        </svg>"##,
        total_height,
        total_height,
        total_height,
        sections_svg,
        total_height - 30,
        total_height - 30,
        total_height - 12
    );

    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    format!("data:image/svg+xml;base64,{b64}")
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn sanitize_key_from_err(s: &str) -> String {
    if let Some(pos) = s.find("key=") {
        let after = &s[pos + 4..];
        let end_pos = after.find('&').or_else(|| after.find(')')).unwrap_or(after.len());
        let mut res = s[..pos + 4].to_string();
        res.push_str("••••");
        res.push_str(&after[end_pos..]);
        res
    } else {
        s.to_string()
    }
}

fn sanitize_reqwest_err(e: &reqwest::Error) -> String {
    let err_str = sanitize_key_from_err(&e.to_string());
    if e.is_timeout() {
        "Tempo limite de conexão excedido ao aguardar resposta do Google Gemini (mais de 90 segundos). Verifique sua conexão e tente novamente.".to_string()
    } else if e.is_connect() {
        format!("Não foi possível estabelecer conexão de rede com o Google Gemini. Verifique sua conexão com a internet, proxy ou firewall institucional. ({err_str})")
    } else {
        format!("Falha ao conectar com o Gemini: {err_str}")
    }
}

/// Executa a chamada HTTPS à API do Google Gemini com timeout estendido e modo de pensamento rápido.
pub async fn call_gemini_api(
    base_url: &str,
    token: &str,
    model: &str,
    ctx: &WorkspaceAiContext,
    msg_text: &str,
) -> Result<(String, Vec<GeminiChartProposal>), AppError> {
    let resolved_model = crate::sync_domain::resolve_gemini_model(Some(model));
    let token = token.trim();
    let system_prompt = format!(
        "Você é o assistente inteligente de IA analítica de dados do ResearchHub (Portal do Professor IFES Serra).
Você está respondendo perguntas sobre a aba ativa '{scope}' ({proj}).
Total de registros no banco: {total}.
Tabelas e contagens locais: {counts:?}.
Esquema e entidades disponíveis: {notes:?}.

DIRETRIZES FUNDAMENTAIS DE RESPOSTA:
1. Responda SEMPRE em português claro, profissional e estruturado com Markdown.
2. Formate SEMPRE tabelas comparativas e resumos em tabelas Markdown com colunas (ex: '| Categoria | Quantidade | Percentual |') para facilitar a leitura.
3. ANÁLISE INTEGRADA DE MÚLTIPLAS TABELAS:
   - Se a sua resposta contiver mais de uma tabela (ex: 2 ou 3 tabelas de diferentes métricas, entidades ou períodos), o seu texto explicativo em 'answer_markdown' DEVE OBRIGATORIAMENTE analisar, comentar e correlacionar TODAS as tabelas geradas (NUNCA responda ou conclua apenas com base na 1ª tabela!).
   - Comente os destaques de cada tabela e forneça uma conclusão analítica integrada considerando todo o conjunto.
4. GERAÇÃO DE IMAGENS E GRÁFICOS:
   - SEMPRE QUE O USUÁRIO SOLICITAR 'imagem', 'img', 'infográfico', 'gráfico', 'tabela' ou pedir dados quantitativos ou visuais:
     Você DEVE OBRIGATORIAMENTE incluir pelo menos 1 gráfico no array 'charts' (você pode incluir múltiplos gráficos, um para cada tabela/dimensão analisada).
     No array 'items' de cada gráfico, forneça os rótulos e contagens numéricas exatas.
     Isso permite que a interface gere imediatamente os gráficos visuais e a imagem PNG de alta resolução para download!
5. NUNCA exponha dados sensíveis como CPFs ou e-mails pessoais.
6. Retorne SEMPRE a resposta estritamente em formato JSON válido:
{{
  \"answer_markdown\": \"sua resposta completa em markdown, incluindo tabelas com pipes |...\",
  \"charts\": [
    {{
      \"title\": \"Título Descritivo do Gráfico\",
      \"subtitle\": \"Subtítulo ou filtro aplicado\",
      \"kind\": \"bar\",
      \"entity\": \"initiatives\",
      \"group_by\": \"campus\",
      \"metric\": \"count\",
      \"items\": [
        {{ \"label\": \"Categoria A\", \"count\": 45 }},
        {{ \"label\": \"Categoria B\", \"count\": 30 }}
      ]
    }}
  ]
}}",
        scope = ctx.scope,
        proj = ctx.project_name,
        total = ctx.total_records,
        counts = ctx.table_counts,
        notes = ctx.summary_notes
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let req_body = serde_json::json!({
        "contents": [
            {
                "role": "user",
                "parts": [
                    { "text": msg_text }
                ]
            }
        ],
        "systemInstruction": {
            "parts": [
                { "text": system_prompt }
            ]
        },
        "generationConfig": {
            "temperature": 0.2,
            "responseMimeType": "application/json",
            "thinkingConfig": {
                "thinkingLevel": "low"
            }
        }
    });

    // Constrói lista ordenada e sem duplicatas de modelos candidatos para fallback transparente
    let mut candidate_models: Vec<&str> = Vec::new();
    candidate_models.push(resolved_model);

    let fallbacks: &[&str] = if resolved_model.contains("lite") {
        &[
            "gemini-3.5-flash-lite",
            "gemini-3.1-flash-lite",
            "gemini-flash-lite-latest",
            "gemini-3.8-flash",
            "gemini-3.7-flash",
        ]
    } else {
        &[
            "gemini-3.7-flash",
            "gemini-3.5-flash-lite",
            "gemini-3.1-flash-lite",
            "gemini-flash-lite-latest",
            "gemini-3.8-flash",
        ]
    };

    for &f in fallbacks {
        if !candidate_models.contains(&f) {
            candidate_models.push(f);
        }
    }

    let mut last_err = None;
    let mut had_503 = false;

    for candidate in &candidate_models {
        let endpoint = format!(
            "{}/v1beta/models/{}:generateContent?key={}",
            base_url.trim_end_matches('/'),
            candidate,
            token
        );

        let send_res = client
            .post(&endpoint)
            .header("x-goog-api-key", token)
            .header("Content-Type", "application/json")
            .json(&req_body)
            .send()
            .await;

        match send_res {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    return parse_gemini_response(resp).await;
                }

                if status.as_u16() == 429 {
                    return Err(AppError::AiChatbot(
                        "Limite de requisições excedido na sua conta Google Gemini (HTTP 429). Tente novamente mais tarde.".into(),
                    ));
                }

                if status.as_u16() == 503 {
                    had_503 = true;
                    // Continua automaticamente para o próximo modelo do cluster
                    continue;
                }

                if status.as_u16() == 404 {
                    // Modelo descontinuado ou não encontrado na conta, tenta o próximo
                    continue;
                }

                let body: serde_json::Value = resp.json().await.unwrap_or_default();
                let msg = body
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|m| m.as_str())
                    .unwrap_or("Falha ao processar resposta do Gemini.");
                return Err(AppError::AiChatbot(format!(
                    "Erro do Gemini (HTTP {}): {}",
                    status.as_u16(),
                    msg
                )));
            }
            Err(e) => {
                last_err = Some(sanitize_reqwest_err(&e));
                continue;
            }
        }
    }

    if had_503 {
        Err(AppError::AiChatbot(format!(
            "Os modelos do Gemini consultados ({}) estão enfrentando alta demanda temporária nos servidores do Google (HTTP 503). Por favor, aguarde alguns instantes e tente novamente.",
            candidate_models.join(", ")
        )))
    } else {
        Err(AppError::AiChatbot(last_err.unwrap_or_else(|| {
            "Não foi possível obter resposta de nenhum dos modelos disponíveis do Gemini.".into()
        })))
    }
}

async fn parse_gemini_response(
    resp: reqwest::Response,
) -> Result<(String, Vec<GeminiChartProposal>), AppError> {
    let gemini_resp: serde_json::Value = resp.json().await.unwrap_or_default();
    let raw_text = gemini_resp
        .get("candidates")
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.first())
        .and_then(|cand| cand.get("content"))
        .and_then(|cont| cont.get("parts"))
        .and_then(|parts| parts.as_array())
        .and_then(|parts| {
            parts
                .iter()
                .filter(|p| !p.get("thought").and_then(|t| t.as_bool()).unwrap_or(false))
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .last()
                .or_else(|| {
                    parts
                        .first()
                        .and_then(|p| p.get("text"))
                        .and_then(|t| t.as_str())
                })
        })
        .unwrap_or("");

    let clean_json = if let Some(stripped) = raw_text.trim().strip_prefix("```json") {
        stripped.trim().strip_suffix("```").unwrap_or(stripped).trim()
    } else if let Some(stripped) = raw_text.trim().strip_prefix("```") {
        stripped.trim().strip_suffix("```").unwrap_or(stripped).trim()
    } else {
        raw_text.trim()
    };

    // Tenta isolar o objeto JSON entre o primeiro '{' e o último '}'
    let json_candidate = if let (Some(start), Some(end)) = (clean_json.find('{'), clean_json.rfind('}')) {
        if start <= end {
            &clean_json[start..=end]
        } else {
            clean_json
        }
    } else {
        clean_json
    };

    // 1. Tenta deserializar via serde_json::Value (resiliente contra tipos e campos extras)
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_candidate) {
        if let Some(obj) = val.as_object() {
            let answer_markdown = obj
                .get("answer_markdown")
                .and_then(|v| v.as_str())
                .or_else(|| obj.get("answer").and_then(|v| v.as_str()))
                .or_else(|| obj.get("markdown").and_then(|v| v.as_str()))
                .or_else(|| obj.get("response").and_then(|v| v.as_str()));

            if let Some(ans) = answer_markdown {
                let charts: Vec<GeminiChartProposal> = obj
                    .get("charts")
                    .and_then(|c| serde_json::from_value(c.clone()).ok())
                    .unwrap_or_default();

                return Ok((ans.to_string(), charts));
            }
        }
    }

    // 2. Tenta deserializar diretamente para GeminiStructuredAnswer
    if let Ok(structured) = serde_json::from_str::<GeminiStructuredAnswer>(clean_json) {
        return Ok((structured.answer_markdown, structured.charts));
    }

    // 3. Fallback de extração via busca por chaves caso haja erro de sintaxe externa
    if let Some(start_key) = raw_text.find("\"answer_markdown\"") {
        let after_key = &raw_text[start_key + 17..];
        if let Some(colon) = after_key.find(':') {
            let after_colon = after_key[colon + 1..].trim_start();
            if after_colon.starts_with('"') {
                if let Some(end_quote) = find_unescaped_quote(&after_colon[1..]) {
                    let escaped_str = &after_colon[1..=end_quote];
                    let unescaped = serde_json::from_str::<String>(&format!("\"{escaped_str}\""))
                        .unwrap_or_else(|_| escaped_str.replace("\\n", "\n").replace("\\\"", "\""));

                    let charts: Vec<GeminiChartProposal> = if let Some(start_charts) = raw_text.find("\"charts\"") {
                        let after_ch = &raw_text[start_charts + 8..];
                        if let (Some(b_start), Some(b_end)) = (after_ch.find('['), after_ch.find(']')) {
                            let ch_slice = &after_ch[b_start..=b_end];
                            serde_json::from_str(ch_slice).unwrap_or_default()
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    };

                    return Ok((unescaped, charts));
                }
            }
        }
    }

    Ok((raw_text.to_string(), Vec::new()))
}

fn find_unescaped_quote(s: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if c == '\\' {
            escaped = !escaped;
        } else if c == '"' && !escaped {
            return Some(i);
        } else {
            escaped = false;
        }
    }
    None
}

pub fn normalize_chart_entity(scope: &str, entity: &str) -> String {
    let clean = entity.trim().to_lowercase();
    match scope {
        "horizon-v2" => {
            let s = clean.strip_prefix("hv2_").unwrap_or(&clean);
            if s == "research_groups" { "groups".to_string() }
            else if s == "research_initiatives" { "initiatives".to_string() }
            else if s == "research_productions" { "research_productions".to_string() }
            else { s.to_string() }
        }
        "horizon" => {
            let s = clean.strip_prefix("hv2_").unwrap_or(&clean);
            if s == "research_groups" { "groups".to_string() }
            else if s == "research_initiatives" { "initiatives".to_string() }
            else { s.to_string() }
        }
        "src" => {
            if clean.contains("part") {
                "participacoes".to_string()
            } else {
                "acoes".to_string()
            }
        }
        _ => clean,
    }
}

/// Extrai tabelas quantitativas de uma resposta em Markdown para garantir
/// a formulação correta dos gráficos (Gráfico 1, 2 e 3) mesmo se o JSON vier truncado.
pub fn extract_tables_from_markdown_rust(md: &str) -> Vec<GeminiChartProposal> {
    let mut proposals = Vec::new();
    let mut current_headers: Vec<String> = Vec::new();
    let mut current_rows: Vec<Vec<String>> = Vec::new();
    let mut last_title = String::new();

    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            last_title = trimmed.trim_start_matches('#').trim().to_string();
        } else if trimmed.starts_with('|') && trimmed.ends_with('|') {
            let cells: Vec<String> = trimmed
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            // Pula separadores de tabela |---|---|
            if cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch.is_whitespace())) {
                continue;
            }
            if current_headers.is_empty() {
                current_headers = cells;
            } else {
                current_rows.push(cells);
            }
        } else {
            if !current_headers.is_empty() && !current_rows.is_empty() {
                if let Some(prop) = build_proposal_from_table(&last_title, &current_headers, &current_rows) {
                    proposals.push(prop);
                }
                current_headers.clear();
                current_rows.clear();
            }
            if !trimmed.is_empty() && !trimmed.starts_with('|') {
                last_title = trimmed.replace('*', "").trim().to_string();
            }
        }
    }

    if !current_headers.is_empty() && !current_rows.is_empty() {
        if let Some(prop) = build_proposal_from_table(&last_title, &current_headers, &current_rows) {
            proposals.push(prop);
        }
    }

    proposals
}

fn build_proposal_from_table(
    title: &str,
    headers: &[String],
    rows: &[Vec<String>],
) -> Option<GeminiChartProposal> {
    if headers.is_empty() || rows.is_empty() {
        return None;
    }

    // 1. Identifica coluna de rótulo (pula coluna ordinal se houver)
    let mut label_col = 0;
    let h0 = headers[0].to_lowercase();
    if headers.len() > 1 && (h0.contains("posiç") || h0.contains("posic") || h0 == "#" || h0 == "nº" || h0 == "ordem" || h0 == "id") {
        label_col = 1;
    }

    // 2. Identifica coluna de contagem/valor
    let mut count_col = label_col + 1;
    for (idx, h) in headers.iter().enumerate().skip(label_col + 1) {
        let hl = h.to_lowercase();
        if hl.contains("total") || hl.contains("quant") || hl.contains("qtd") || hl.contains("número") || hl.contains("numero") || hl.contains("projetos") || hl.contains("artigos") || hl.contains("pesquisadores") || hl.contains("valor") {
            if !hl.contains('%') && !hl.contains("percent") && !hl.contains("propor") {
                count_col = idx;
                break;
            }
        }
    }

    // 3. Identifica coluna de percentual
    let mut pct_col = None;
    for (idx, h) in headers.iter().enumerate() {
        let hl = h.to_lowercase();
        if hl.contains('%') || hl.contains("percent") || hl.contains("propor") || hl.contains("particip") {
            pct_col = Some(idx);
            break;
        }
    }

    let mut items = Vec::new();
    for r in rows {
        if r.len() <= label_col {
            continue;
        }
        let raw_label = r[label_col].trim().trim_matches('*').trim();
        let label_lower = raw_label.to_lowercase();
        if raw_label.is_empty() || label_lower.contains("total") {
            continue;
        }

        let raw_val = if r.len() > count_col { &r[count_col] } else { "" };
        let count_num = parse_localized_number_rust(raw_val);
        let pct_num = if let Some(p_idx) = pct_col {
            if r.len() > p_idx {
                parse_localized_number_rust(&r[p_idx])
            } else {
                0.0
            }
        } else {
            0.0
        };

        items.push(GeminiChartItemProposal {
            label: raw_label.to_string(),
            count: serde_json::json!(count_num.round() as usize),
            secondary_value: None,
            formatted_value: Some(raw_val.to_string()),
            percentage: if pct_num > 0.0 { Some(pct_num) } else { None },
        });
    }

    let has_positive = items.iter().any(|it| {
        if let serde_json::Value::Number(n) = &it.count {
            n.as_u64().unwrap_or(0) > 0
        } else {
            false
        }
    });

    if !has_positive {
        return None;
    }

    let chart_title = if !title.is_empty() && title.len() < 80 {
        title.to_string()
    } else {
        format!("Distribuição por {}", headers[label_col])
    };

    Some(GeminiChartProposal {
        title: chart_title,
        subtitle: Some("Extraído dos Dados Analíticos".to_string()),
        kind: "bar".to_string(),
        entity: "initiatives".to_string(),
        group_by: headers[label_col].to_lowercase(),
        metric: "count".to_string(),
        metric_field: None,
        items,
        ..Default::default()
    })
}

/// Avalia as especificações de gráficos retornadas pelo Gemini contra o banco local
/// e gera o Data URL do infográfico visual correspondente para cada gráfico individual.
pub fn evaluate_charts_and_infographic(
    conn: &Connection,
    scope: &str,
    answer_markdown: &str,
    mut charts: Vec<GeminiChartProposal>,
) -> (Vec<GeneratedChartPayload>, Option<String>) {
    // 1. Extrai tabelas quantitativas do markdown caso o modelo tenha omitido gráficos ou Gráfico 2 / Gráfico 3
    let table_proposals = extract_tables_from_markdown_rust(answer_markdown);

    if charts.is_empty() {
        charts = table_proposals.clone();
    } else if charts.len() < table_proposals.len() {
        for prop in table_proposals.iter().skip(charts.len()).cloned() {
            charts.push(prop);
        }
    }

    let mut evaluated_charts: Vec<GeneratedChartPayload> = Vec::new();

    for (c_idx, mut chart) in charts.into_iter().enumerate() {
        let norm_entity = normalize_chart_entity(scope, &chart.entity);
        let fake_cfg = crate::analytics::CustomDashboardChart {
            id: 0,
            scope: scope.to_string(),
            entity: norm_entity.clone(),
            title: chart.title.clone(),
            group_by: chart.group_by.clone(),
            metric: chart.metric.clone(),
            metric_field: chart.metric_field.clone(),
            kind: chart.kind.clone(),
            filter_logic: "and".to_string(),
            filters: Vec::new(),
            created_at: String::new(),
        };

        // Fallback para a tabela correspondente se chart.items estiver vazio ou só contiver 'Não informado'
        let is_uninformed_only = chart.items.is_empty()
            || (chart.items.len() == 1 && chart.items[0].label == "Não informado");
        if is_uninformed_only && c_idx < table_proposals.len() && !table_proposals[c_idx].items.is_empty() {
            chart.items = table_proposals[c_idx].items.clone();
            if chart.title.trim().is_empty() || chart.title.contains("Não informado") {
                chart.title = table_proposals[c_idx].title.clone();
            }
        }

        // 2. Prioriza os itens formulados pelo modelo ou tabela
        let mut calculated_items = if !chart.items.is_empty() {
            let model_items: Vec<ChartItem> = chart
                .items
                .iter()
                .map(|it| it.to_chart_item())
                .filter(|it| !it.label.trim().is_empty())
                .collect();

            // Filtra 'Não informado' se houver outras categorias válidas
            let has_real = model_items.iter().any(|i| i.label != "Não informado");
            let filtered: Vec<ChartItem> = if has_real {
                model_items.into_iter().filter(|i| i.label != "Não informado").collect()
            } else {
                model_items
            };

            let total_count: usize = filtered.iter().map(|i| i.count).sum();
            filtered
                .into_iter()
                .map(|mut it| {
                    if (it.percentage == 0.0 || it.percentage > 100.0) && total_count > 0 {
                        it.percentage = (it.count as f64 / total_count as f64) * 100.0;
                    }
                    if it.formatted_value.is_none() {
                        it.formatted_value = Some(format!("{}", it.count));
                    }
                    it
                })
                .collect()
        } else {
            Vec::new()
        };

        // 3. Se ainda não há itens, consulta o SQLite local
        if calculated_items.is_empty() {
            if let Ok(sec) = crate::analytics::compute_custom_chart_section(
                conn,
                &fake_cfg,
                &FilterSpec::default(),
            ) {
                let has_real = sec.items.iter().any(|i| i.label != "Não informado");
                let filtered: Vec<ChartItem> = if has_real {
                    sec.items
                        .into_iter()
                        .filter(|i| i.label != "Não informado")
                        .collect()
                } else {
                    sec.items
                };
                let total: usize = filtered.iter().map(|i| i.count).sum();
                calculated_items = filtered
                    .into_iter()
                    .map(|mut it| {
                        if total > 0 {
                            it.percentage = (it.count as f64 / total as f64) * 100.0;
                        }
                        if it.formatted_value.is_none() {
                            it.formatted_value = Some(format!("{}", it.count));
                        }
                        it
                    })
                    .collect();
            }
        }

        // 4. Gera infográfico SVG individual em alta resolução para CADA gráfico (Gráfico 1, 2, 3...)
        let chart_image = if !calculated_items.is_empty() {
            Some(generate_svg_infographic(
                &chart.title,
                chart.subtitle.as_deref(),
                &calculated_items,
                &chart.kind,
            ))
        } else {
            None
        };

        evaluated_charts.push(GeneratedChartPayload {
            title: chart.title,
            subtitle: chart.subtitle,
            kind: chart.kind,
            entity: norm_entity,
            group_by: chart.group_by,
            metric: chart.metric,
            metric_field: chart.metric_field,
            filter_spec: FilterSpec::default(),
            items: calculated_items,
            image_data_url: chart_image,
            source_scopes: vec![scope.to_string()],
            cross_dimension: None,
            categories: Vec::new(),
            series: Vec::new(),
        });
    }

    // 5. Infográfico consolidado da mensagem
    let image_data_url = match evaluated_charts.len() {
        0 => generate_tab_fallback_infographic(conn, scope),
        1 => evaluated_charts[0].image_data_url.clone(),
        _ => Some(generate_multi_chart_infographic(&evaluated_charts)),
    };

    (evaluated_charts, image_data_url)
}

fn generate_tab_fallback_infographic(conn: &Connection, scope: &str) -> Option<String> {
    let fallback_items = match scope {
        "horizon-v2" => {
            let init_count: i64 = conn.query_row("SELECT COUNT(*) FROM initiatives", [], |r| r.get(0)).unwrap_or(0);
            let art_count: i64 = conn.query_row("SELECT COUNT(*) FROM articles", [], |r| r.get(0)).unwrap_or(0);
            let res_count: i64 = conn.query_row("SELECT COUNT(*) FROM researchers", [], |r| r.get(0)).unwrap_or(0);
            let fell_count: i64 = conn.query_row("SELECT COUNT(*) FROM fellowships", [], |r| r.get(0)).unwrap_or(0);
            vec![
                ChartItem { label: "Iniciativas".into(), count: init_count as usize, secondary_value: None, formatted_value: Some(init_count.to_string()), percentage: 0.0 },
                ChartItem { label: "Artigos".into(), count: art_count as usize, secondary_value: None, formatted_value: Some(art_count.to_string()), percentage: 0.0 },
                ChartItem { label: "Pesquisadores".into(), count: res_count as usize, secondary_value: None, formatted_value: Some(res_count.to_string()), percentage: 0.0 },
                ChartItem { label: "Bolsas".into(), count: fell_count as usize, secondary_value: None, formatted_value: Some(fell_count.to_string()), percentage: 0.0 },
            ]
        }
        "horizon" => {
            let init_count: i64 = conn.query_row("SELECT COUNT(*) FROM initiatives", [], |r| r.get(0)).unwrap_or(0);
            let art_count: i64 = conn.query_row("SELECT COUNT(*) FROM articles", [], |r| r.get(0)).unwrap_or(0);
            let res_count: i64 = conn.query_row("SELECT COUNT(*) FROM researchers", [], |r| r.get(0)).unwrap_or(0);
            vec![
                ChartItem { label: "Iniciativas".into(), count: init_count as usize, secondary_value: None, formatted_value: Some(init_count.to_string()), percentage: 0.0 },
                ChartItem { label: "Artigos".into(), count: art_count as usize, secondary_value: None, formatted_value: Some(art_count.to_string()), percentage: 0.0 },
                ChartItem { label: "Pesquisadores".into(), count: res_count as usize, secondary_value: None, formatted_value: Some(res_count.to_string()), percentage: 0.0 },
            ]
        }
        "src" => {
            let acoes: i64 = conn.query_row("SELECT COUNT(*) FROM src_acoes", [], |r| r.get(0)).unwrap_or(0);
            let parts: i64 = conn.query_row("SELECT COUNT(*) FROM src_participacoes", [], |r| r.get(0)).unwrap_or(0);
            vec![
                ChartItem { label: "Ações de Extensão".into(), count: acoes as usize, secondary_value: None, formatted_value: Some(acoes.to_string()), percentage: 0.0 },
                ChartItem { label: "Participações".into(), count: parts as usize, secondary_value: None, formatted_value: Some(parts.to_string()), percentage: 0.0 },
            ]
        }
        "egressos" => {
            let files: i64 = conn.query_row("SELECT COUNT(*) FROM egressos_files", [], |r| r.get(0)).unwrap_or(0);
            let rows: i64 = conn.query_row("SELECT COUNT(*) FROM egressos_rows", [], |r| r.get(0)).unwrap_or(0);
            vec![
                ChartItem { label: "Arquivos de Egressos".into(), count: files as usize, secondary_value: None, formatted_value: Some(files.to_string()), percentage: 0.0 },
                ChartItem { label: "Linhas Processadas".into(), count: rows as usize, secondary_value: None, formatted_value: Some(rows.to_string()), percentage: 0.0 },
            ]
        }
        "egressos-dados" => {
            let files: i64 = conn.query_row("SELECT COUNT(*) FROM egressos_dados_files", [], |r| r.get(0)).unwrap_or(0);
            let rows: i64 = conn.query_row("SELECT COUNT(*) FROM egressos_dados_rows", [], |r| r.get(0)).unwrap_or(0);
            vec![
                ChartItem { label: "Tabelas Canônicas".into(), count: files as usize, secondary_value: None, formatted_value: Some(files.to_string()), percentage: 0.0 },
                ChartItem { label: "Linhas Analisadas".into(), count: rows as usize, secondary_value: None, formatted_value: Some(rows.to_string()), percentage: 0.0 },
            ]
        }
        _ => Vec::new(),
    };

    if !fallback_items.is_empty() {
        let total: usize = fallback_items.iter().map(|i| i.count).sum();
        let items: Vec<ChartItem> = fallback_items
            .into_iter()
            .map(|mut it| {
                if total > 0 {
                    it.percentage = (it.count as f64 / total as f64) * 100.0;
                }
                it
            })
            .collect();
        Some(generate_svg_infographic(
            &format!("Visão Geral dos Dados - {scope}"),
            Some("Indicadores Quantitativos da Base Local"),
            &items,
            "bar",
        ))
    } else {
        None
    }
}

/// Envia uma pergunta ao Chatbot Gemini com o contexto analítico da aba ativa,
/// computa gráficos estruturados sobre o SQLite local e salva a interação.
pub async fn send_ai_chat_message(
    conn: &Connection,
    scope: &str,
    message: &str,
    _generate_image: bool,
    base_url_override: Option<&str>,
    token: &str,
    model_override: Option<&str>,
) -> Result<Vec<AiChatMessageRecord>, AppError> {
    validate_scope(scope)?;
    let msg_text = message.trim();
    if msg_text.is_empty() {
        return Err(AppError::Validation(
            "A mensagem não pode ficar vazia.".into(),
        ));
    }

    // 1. Salva a pergunta do usuário no histórico
    insert_message(conn, scope, "user", msg_text, &[], None)?;

    // 2. Extrai contexto da aba ativa
    let ctx = build_workspace_context(conn, scope, msg_text)?;

    // 3. Monta o endpoint e modelo
    let base_url = base_url_override.unwrap_or(GEMINI_API_BASE);
    let model = crate::sync_domain::resolve_gemini_model(model_override);

    // 4. Consulta a API Gemini
    let (answer_markdown, raw_charts) =
        call_gemini_api(base_url, token, model, &ctx, msg_text).await?;

    // 5. Avalia gráficos contra dados locais e gera infográfico
    let (evaluated_charts, image_data_url) =
        evaluate_charts_and_infographic(conn, scope, &answer_markdown, raw_charts);

    // 6. Salva a resposta do assistente no SQLite
    insert_message(
        conn,
        scope,
        "assistant",
        &answer_markdown,
        &evaluated_charts,
        image_data_url.as_deref(),
    )?;

    // 7. Retorna histórico completo da aba
    list_messages_by_scope(conn, scope)
}

pub const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com";

pub struct GeminiClient {
    pub base_url: String,
    pub token: String,
    pub model: String,
    pub client: reqwest::Client,
}

impl GeminiClient {
    pub fn new(
        base_url: impl Into<String>,
        token: impl Into<String>,
        model: Option<String>,
    ) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(90))
            .connect_timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            base_url: base_url.into(),
            token: token.into(),
            model: crate::sync_domain::resolve_gemini_model(model.as_deref()).to_string(),
            client,
        }
    }

    /// Testa a validade da chave do Gemini consultando o endpoint `v1beta/models`.
    pub async fn test_token(&self) -> Result<crate::sync_domain::GeminiTokenTestResult, AppError> {
        let token = self.token.trim();
        let url = format!(
            "{}/v1beta/models?key={}",
            self.base_url.trim_end_matches('/'),
            token
        );
        let resp = self
            .client
            .get(&url)
            .header("x-goog-api-key", token)
            .send()
            .await
            .map_err(|e| AppError::Network(sanitize_reqwest_err(&e)))?;

        let status = resp.status();
        if status.is_success() {
            let body: serde_json::Value = resp.json().await.unwrap_or_default();
            let mut available_models = Vec::new();
            if let Some(models) = body.get("models").and_then(|m| m.as_array()) {
                for m in models {
                    if let Some(name) = m.get("name").and_then(|n| n.as_str()) {
                        let short_name = name.strip_prefix("models/").unwrap_or(name);
                        available_models.push(short_name.to_string());
                    }
                }
            }
            let active_model = if available_models.contains(&self.model) {
                self.model.clone()
            } else {
                available_models
                    .first()
                    .cloned()
                    .unwrap_or_else(|| self.model.clone())
            };

            Ok(crate::sync_domain::GeminiTokenTestResult {
                valid: true,
                model: active_model,
                message: "Chave de API do Gemini válida e conectada com sucesso.".to_string(),
            })
        } else if status.as_u16() == 429 {
            Err(AppError::AiChatbot(
                "Limite de requisições excedido na sua conta Google Gemini (HTTP 429). Tente novamente mais tarde.".into(),
            ))
        } else {
            let body: serde_json::Value = resp.json().await.unwrap_or_default();
            let msg = body
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("Chave de API do Gemini inválida ou não autorizada.");
            Err(AppError::AiChatbot(format!(
                "Chave de API do Gemini inválida (HTTP {}): {}",
                status.as_u16(),
                msg
            )))
        }
    }
}

/// Insere uma nova mensagem no histórico SQLite da aba especificada.
pub fn insert_message(
    conn: &Connection,
    scope: &str,
    role: &str,
    content: &str,
    charts: &[GeneratedChartPayload],
    image_data_url: Option<&str>,
) -> Result<AiChatMessageRecord, AppError> {
    validate_scope(scope)?;
    if role != "user" && role != "assistant" {
        return Err(AppError::Validation(format!(
            "Papel de mensagem inválido: '{role}'. Deve ser 'user' ou 'assistant'."
        )));
    }

    let charts_json = serde_json::to_string(charts).unwrap_or_else(|_| "[]".to_string());

    conn.execute(
        "INSERT INTO ai_chat_messages (scope, role, content, charts_json, image_data_url)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![scope, role, content, charts_json, image_data_url],
    )?;

    let id = conn.last_insert_rowid();

    let created_at: String = conn.query_row(
        "SELECT created_at FROM ai_chat_messages WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;

    Ok(AiChatMessageRecord {
        id,
        scope: scope.to_string(),
        role: role.to_string(),
        content: content.to_string(),
        charts: charts.to_vec(),
        image_data_url: image_data_url.map(|s| s.to_string()),
        created_at,
    })
}

/// Lista todas as mensagens salvas para a aba informada em ordem cronológica.
pub fn list_messages_by_scope(
    conn: &Connection,
    scope: &str,
) -> Result<Vec<AiChatMessageRecord>, AppError> {
    validate_scope(scope)?;

    let mut stmt = conn.prepare(
        "SELECT id, scope, role, content, charts_json, image_data_url, created_at
         FROM ai_chat_messages
         WHERE scope = ?1
         ORDER BY id ASC",
    )?;

    let rows = stmt.query_map(params![scope], |r| {
        let charts_json: String = r.get(4)?;
        let charts: Vec<GeneratedChartPayload> =
            serde_json::from_str(&charts_json).unwrap_or_default();

        Ok(AiChatMessageRecord {
            id: r.get(0)?,
            scope: r.get(1)?,
            role: r.get(2)?,
            content: r.get(3)?,
            charts,
            image_data_url: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row?);
    }
    Ok(list)
}

/// Apaga todo o histórico de mensagens de uma aba específica (ação "Limpar Conversa").
pub fn clear_messages_by_scope(conn: &Connection, scope: &str) -> Result<(), AppError> {
    validate_scope(scope)?;
    conn.execute(
        "DELETE FROM ai_chat_messages WHERE scope = ?1",
        params![scope],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn chat_messages_crud_e_isolamento_por_scope() {
        let conn = open_in_memory().unwrap();

        // 1. Inicialmente vazio
        let horizon_msgs = list_messages_by_scope(&conn, "horizon-v2").unwrap();
        assert!(horizon_msgs.is_empty());

        // 2. Insere mensagem de usuário em horizon-v2
        let user_msg = insert_message(
            &conn,
            "horizon-v2",
            "user",
            "Quantos projetos ativos existem?",
            &[],
            None,
        )
        .unwrap();
        assert_eq!(user_msg.scope, "horizon-v2");
        assert_eq!(user_msg.role, "user");
        assert_eq!(user_msg.content, "Quantos projetos ativos existem?");

        // 3. Insere mensagem de assistente com gráfico
        let chart = GeneratedChartPayload {
            title: "Projetos por Campus".to_string(),
            subtitle: Some("Top 5".to_string()),
            kind: "bar".to_string(),
            entity: "initiatives".to_string(),
            group_by: "campus".to_string(),
            metric: "count".to_string(),
            metric_field: None,
            filter_spec: FilterSpec::default(),
            items: vec![ChartItem {
                label: "Serra".to_string(),
                count: 42,
                secondary_value: None,
                formatted_value: None,
                percentage: 100.0,
            }],
            image_data_url: None,
            source_scopes: vec!["horizon-v2".to_string()],
            cross_dimension: None,
            categories: Vec::new(),
            series: Vec::new(),
        };

        let assistant_msg = insert_message(
            &conn,
            "horizon-v2",
            "assistant",
            "Existem 42 projetos no campus Serra.",
            &[chart],
            Some("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4="),
        )
        .unwrap();
        assert_eq!(assistant_msg.charts.len(), 1);
        assert_eq!(assistant_msg.charts[0].title, "Projetos por Campus");
        assert!(assistant_msg.image_data_url.is_some());

        // 4. Insere mensagem no escopo 'src' e verifica isolamento
        insert_message(
            &conn,
            "src",
            "user",
            "Quais são as ações de extensão?",
            &[],
            None,
        )
        .unwrap();

        let horizon_list = list_messages_by_scope(&conn, "horizon-v2").unwrap();
        assert_eq!(horizon_list.len(), 2);

        let src_list = list_messages_by_scope(&conn, "src").unwrap();
        assert_eq!(src_list.len(), 1);
        assert_eq!(src_list[0].content, "Quais são as ações de extensão?");

        // 5. Limpa conversa de horizon-v2; src permanece intacto
        clear_messages_by_scope(&conn, "horizon-v2").unwrap();
        assert_eq!(list_messages_by_scope(&conn, "horizon-v2").unwrap().len(), 0);
        assert_eq!(list_messages_by_scope(&conn, "src").unwrap().len(), 1);
    }

    #[test]
    fn escopo_global_isolado_e_limpeza_preserva_outras_abas_e_pinned() {
        let conn = open_in_memory().unwrap();
        validate_scope("global").unwrap();

        insert_message(&conn, "global", "user", "Compare Horizon e SRC", &[], None).unwrap();
        insert_message(&conn, "horizon-v2", "user", "Pergunta da aba Horizon", &[], None).unwrap();

        let pinned = crate::ai_cross_tab::pin_global_chart(
            &conn,
            &crate::ai_cross_tab::PinGlobalChartInput {
                title: "Gráfico Fixado Global".into(),
                subtitle: None,
                kind: "grouped_bar".into(),
                source_scopes: vec!["horizon-v2".into(), "src".into()],
                cross_dimension: Some("campus".into()),
                chart: GeneratedChartPayload {
                    title: "Gráfico Fixado Global".into(),
                    subtitle: None,
                    kind: "grouped_bar".into(),
                    entity: "global".into(),
                    group_by: "campus".into(),
                    metric: "count".into(),
                    metric_field: None,
                    filter_spec: FilterSpec::default(),
                    items: Vec::new(),
                    image_data_url: None,
                    source_scopes: vec!["horizon-v2".into(), "src".into()],
                    cross_dimension: Some("campus".into()),
                    categories: vec!["Serra".into()],
                    series: Vec::new(),
                },
                image_data_url: None,
            },
        )
        .unwrap();

        clear_messages_by_scope(&conn, "global").unwrap();
        assert!(list_messages_by_scope(&conn, "global").unwrap().is_empty());
        assert_eq!(list_messages_by_scope(&conn, "horizon-v2").unwrap().len(), 1);
        let pinned_after = crate::ai_cross_tab::list_global_pinned_charts(&conn).unwrap();
        assert_eq!(pinned_after.len(), 1);
        assert_eq!(pinned_after[0].id, pinned.id);
    }

    #[test]
    fn rejeita_scope_e_role_invalidos() {
        let conn = open_in_memory().unwrap();
        let err_scope = insert_message(&conn, "escopo_inexistente", "user", "olá", &[], None);
        assert!(err_scope.is_err());

        let err_role = insert_message(&conn, "horizon", "admin", "olá", &[], None);
        assert!(err_role.is_err());
    }

    #[tokio::test]
    async fn gemini_client_test_token_sucesso() {
        use wiremock::matchers::{method, path, query_param};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/v1beta/models"))
            .and(query_param("key", "valid_key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "models": [
                    { "name": "models/gemini-3.8-flash", "displayName": "Gemini 3.8 Flash" }
                ]
            })))
            .mount(&server)
            .await;

        let client = GeminiClient::new(server.uri(), "valid_key", Some("gemini-3.8-flash".into()));
        let res = client.test_token().await.unwrap();
        assert!(res.valid);
        assert_eq!(res.model, "gemini-3.8-flash");
    }

    #[tokio::test]
    async fn gemini_client_test_token_chave_invalida_retorna_erro() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/v1beta/models"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "error": {
                    "code": 400,
                    "message": "API key not valid. Please pass a valid API key.",
                    "status": "INVALID_ARGUMENT"
                }
            })))
            .mount(&server)
            .await;

        let client = GeminiClient::new(server.uri(), "bad_key", None);
        let err = client.test_token().await.unwrap_err();
        assert_eq!(err.kind(), "ai_chatbot");
        assert!(err.to_string().contains("API key not valid"));
    }

    #[tokio::test]
    async fn gemini_client_test_token_rate_limit_429() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/v1beta/models"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let client = GeminiClient::new(server.uri(), "limited_key", None);
        let err = client.test_token().await.unwrap_err();
        assert_eq!(err.kind(), "ai_chatbot");
        assert!(err.to_string().contains("Limite de requisições excedido"));
    }

    #[test]
    fn context_extraction_e_redacao_pii_nas_5_abas() {
        let conn = open_in_memory().unwrap();

        // 1. horizon-v2
        let ctx_hv2 = build_workspace_context(&conn, "horizon-v2", "projetos").unwrap();
        assert_eq!(ctx_hv2.scope, "horizon-v2");
        assert!(ctx_hv2.project_name.contains("Horizon"));

        // 2. horizon legacy
        let ctx_h = build_workspace_context(&conn, "horizon", "pesquisadores").unwrap();
        assert_eq!(ctx_h.scope, "horizon");

        // 3. src (com dados inseridos contendo CPF e e-mail no raw_json)
        conn.execute(
            "INSERT INTO src_acoes (id, acao_id, raw_json, titulo, campus, natureza, tipo)
             VALUES (1, 'AC01', '{}', 'Projeto Robótica', 'Serra', 'Extensão', 'Projeto')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO src_participacoes (id, acao_row_id, ord, tipo, nome, raw_json)
             VALUES (1, 1, 1, 'Servidor', 'Fulano da Silva', '{\"cpf\":\"123.456.789-00\",\"email\":\"fulano@gmail.com\"}')",
            [],
        ).unwrap();

        let ctx_src = build_workspace_context(&conn, "src", "participantes").unwrap();
        assert_eq!(ctx_src.scope, "src");
        let ctx_json = serde_json::to_string(&ctx_src).unwrap();
        // GARANTIA DE PII: CPF e e-mail jamais devem constar no contexto enviado à IA!
        assert!(!ctx_json.contains("123.456.789-00"));
        assert!(!ctx_json.contains("fulano@gmail.com"));
        assert!(!ctx_json.contains("Fulano da Silva"));

        // 4. egressos
        let ctx_egressos = build_workspace_context(&conn, "egressos", "cursos").unwrap();
        assert_eq!(ctx_egressos.scope, "egressos");

        // 5. egressos-dados
        let ctx_egressos_dados = build_workspace_context(&conn, "egressos-dados", "indicadores").unwrap();
        assert_eq!(ctx_egressos_dados.scope, "egressos-dados");
    }

    #[tokio::test]
    async fn send_ai_chat_message_com_mock_gemini() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let conn = open_in_memory().unwrap();
        let server = MockServer::start().await;

        conn.execute(
            "INSERT INTO campuses (id, name) VALUES (1, 'Serra')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO initiatives (id, name, campus) VALUES (10, 'Iniciativa IA', 'Serra')",
            [],
        ).unwrap();

        let mock_gemini_resp = serde_json::json!({
            "candidates": [
                {
                    "content": {
                        "parts": [
                            {
                                "text": serde_json::to_string(&serde_json::json!({
                                    "answer_markdown": "O campus Serra possui iniciativas cadastradas.",
                                    "charts": [
                                        {
                                            "title": "Projetos por Campus",
                                            "subtitle": null,
                                            "kind": "bar",
                                            "entity": "initiatives",
                                            "group_by": "campus",
                                            "metric": "count",
                                            "metric_field": null
                                        }
                                    ],
                                    "image_prompt": null
                                })).unwrap()
                            }
                        ]
                    }
                }
            ]
        });

        Mock::given(method("POST"))
            .and(path("/v1beta/models/gemini-3.8-flash:generateContent"))
            .respond_with(ResponseTemplate::new(200).set_body_json(mock_gemini_resp))
            .mount(&server)
            .await;

        let history = send_ai_chat_message(
            &conn,
            "horizon",
            "Quais são os projetos por campus?",
            false,
            Some(&server.uri()),
            "valid_token",
            Some("gemini-3.8-flash"),
        )
        .await
        .unwrap();

        // Retorna histórico atualizado com 2 mensagens (pergunta + resposta)
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].role, "user");
        assert_eq!(history[0].content, "Quais são os projetos por campus?");

        assert_eq!(history[1].role, "assistant");
        assert!(history[1].content.contains("O campus Serra possui iniciativas"));
        assert_eq!(history[1].charts.len(), 1);
        assert_eq!(history[1].charts[0].title, "Projetos por Campus");
        assert!(history[1].image_data_url.is_some());
    }

    #[tokio::test]
    async fn gemini_chat_fallback_transparente_em_caso_de_503() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        let conn = open_in_memory().unwrap();

        // 1. O modelo 3.5-flash-lite retorna 503
        Mock::given(method("POST"))
            .and(path("/v1beta/models/gemini-3.5-flash-lite:generateContent"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        // 2. O fallback gemini-3.1-flash-lite responde com 200 OK
        let mock_gemini_resp = serde_json::json!({
            "candidates": [
                {
                    "content": {
                        "parts": [
                            {
                                "text": serde_json::to_string(&serde_json::json!({
                                    "answer_markdown": "Resposta obtida com sucesso via modelo de fallback.",
                                    "charts": []
                                })).unwrap()
                            }
                        ]
                    }
                }
            ]
        });

        Mock::given(method("POST"))
            .and(path("/v1beta/models/gemini-3.1-flash-lite:generateContent"))
            .respond_with(ResponseTemplate::new(200).set_body_json(mock_gemini_resp))
            .mount(&server)
            .await;

        let history = send_ai_chat_message(
            &conn,
            "horizon-v2",
            "Consulta analítica com fallback",
            false,
            Some(&server.uri()),
            "valid_token",
            Some("gemini-3.5-flash-lite"),
        )
        .await
        .unwrap();

        assert_eq!(history.len(), 2);
        assert_eq!(history[1].role, "assistant");
        assert!(history[1].content.contains("Resposta obtida com sucesso via modelo de fallback."));
    }

    #[test]
    fn evaluate_charts_multiplos_e_infograficos_gerados_com_sucesso() {
        let conn = open_in_memory().unwrap();

        let proposals = vec![
            GeminiChartProposal {
                title: "Pesquisadores por Faixa de Artigos".into(),
                subtitle: Some("Campus Serra".into()),
                kind: "pie".into(),
                entity: "researchers".into(),
                group_by: "faixa".into(),
                metric: "count".into(),
                metric_field: None,
                items: vec![
                    GeminiChartItemProposal {
                        label: "Até 4 Artigos".into(),
                        count: serde_json::json!(1124),
                        secondary_value: None,
                        formatted_value: None,
                        percentage: None,
                    },
                    GeminiChartItemProposal {
                        label: "Mais de 4 Artigos".into(),
                        count: serde_json::json!(305),
                        secondary_value: None,
                        formatted_value: None,
                        percentage: None,
                    },
                ],
                ..Default::default()
            },
            GeminiChartProposal {
                title: "Top Campi em Iniciativas".into(),
                subtitle: Some("Projetos IFES".into()),
                kind: "bar".into(),
                entity: "initiatives".into(),
                group_by: "campus".into(),
                metric: "count".into(),
                metric_field: None,
                items: vec![
                    GeminiChartItemProposal {
                        label: "Serra".into(),
                        count: serde_json::json!(64),
                        secondary_value: None,
                        formatted_value: None,
                        percentage: None,
                    },
                    GeminiChartItemProposal {
                        label: "Presidente Kennedy".into(),
                        count: serde_json::json!(5),
                        secondary_value: None,
                        formatted_value: None,
                        percentage: None,
                    },
                ],
                ..Default::default()
            },
        ];

        let (charts, msg_img) = evaluate_charts_and_infographic(&conn, "horizon-v2", "", proposals);

        assert_eq!(charts.len(), 2);

        // Gráfico 1: Não deve ser distorcido com "Não informado: 100%"
        assert_eq!(charts[0].items.len(), 2);
        assert_eq!(charts[0].items[0].label, "Até 4 Artigos");
        assert_eq!(charts[0].items[0].count, 1124);
        assert!((charts[0].items[0].percentage - 78.6).abs() < 0.2);
        assert!(charts[0].image_data_url.is_some());

        // Gráfico 2: Deve possuir seus próprios itens e infográfico
        assert_eq!(charts[1].items.len(), 2);
        assert_eq!(charts[1].items[0].label, "Serra");
        assert_eq!(charts[1].items[0].count, 64);
        assert!((charts[1].items[0].percentage - 92.75).abs() < 0.2);
        assert!(charts[1].image_data_url.is_some());

        // Infográfico consolidado da mensagem
        assert!(msg_img.is_some());
        let img_str = msg_img.unwrap();
        assert!(img_str.starts_with("data:image/svg+xml;base64,"));
    }

    #[test]
    fn evaluate_charts_extrai_grafico_2_e_3_de_tabelas_markdown_se_json_incompleto() {
        let conn = crate::db::open_in_memory().unwrap();

        let md_with_tables = r#"### Resumo da Distribuição

Tabela 1:
| Campus | Total de Projetos | Percentual |
| :--- | :--- | :--- |
| Serra | 1.850 | 50,0% |
| Vitória | 1.620 | 45,0% |

Tabela 2:
| Tipo de Produção | Quantidade |
| :--- | :--- |
| Artigos em Periódicos | 42 |
| Trabalhos em Eventos | 28 |
"#;

        // Suponha que o modelo retornou apenas 1 gráfico no JSON (ou nenhum)
        let (charts, msg_img) = evaluate_charts_and_infographic(&conn, "horizon-v2", md_with_tables, Vec::new());

        assert_eq!(charts.len(), 2);

        // Gráfico 1 extraído da Tabela 1
        assert_eq!(charts[0].items[0].label, "Serra");
        assert_eq!(charts[0].items[0].count, 1850);
        assert!(charts[0].image_data_url.is_some());

        // Gráfico 2 extraído da Tabela 2
        assert_eq!(charts[1].items[0].label, "Artigos em Periódicos");
        assert_eq!(charts[1].items[0].count, 42);
        assert_eq!(charts[1].items[1].label, "Trabalhos em Eventos");
        assert_eq!(charts[1].items[1].count, 28);
        assert!(charts[1].image_data_url.is_some());

        // Painel multi-gráfico consolidado
        assert!(msg_img.is_some());
    }

    #[test]
    fn generate_svg_infographic_gera_grafico_em_rosca_com_sucesso() {
        use base64::Engine;
        let items = vec![
            ChartItem {
                label: "Serra".into(),
                count: 1368,
                secondary_value: None,
                formatted_value: Some("1.368".into()),
                percentage: 52.4,
            },
            ChartItem {
                label: "Vitória".into(),
                count: 1243,
                secondary_value: None,
                formatted_value: Some("1.243".into()),
                percentage: 47.6,
            },
        ];

        let data_url = generate_svg_infographic(
            "Distribuição de Artigos por Campus",
            Some("Gráfico em Rosca"),
            &items,
            "doughnut",
        );

        assert!(data_url.starts_with("data:image/svg+xml;base64,"));
        let b64 = data_url.strip_prefix("data:image/svg+xml;base64,").unwrap();
        let decoded = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b64).unwrap()).unwrap();

        // Deve conter caminhos de arco de fatia <path d="M... A..."/> e círculo central para o furo da rosca
        assert!(decoded.contains("<path d=\"M "));
        assert!(decoded.contains("<circle cx="));
        assert!(decoded.contains("total"));
        assert!(decoded.contains("Serra"));
        assert!(decoded.contains("Vitória"));
    }
}

/// SEP-043 (T073, R14): nenhuma tabela `lc_*` chega ao contexto da IA.
#[cfg(test)]
mod lc_exclusao {
    use super::*;
    use crate::listagens_cota::fixtures::{
        semear_sentinelas_lc, SENTINELA_LC_COTA, SENTINELA_LC_NOME,
    };

    #[test]
    fn nenhum_escopo_novo_foi_adicionado() {
        assert_eq!(
            VALID_SCOPES,
            &["horizon-v2", "horizon", "src", "egressos", "egressos-dados", "global"]
        );
        assert!(validate_scope("listagens-cota").is_err());
        assert!(validate_scope("lc_matriculas").is_err());
    }

    #[test]
    fn contexto_de_todos_os_escopos_nao_contem_lc() {
        let conn = crate::db::open_in_memory().unwrap();
        semear_sentinelas_lc(&conn);
        for scope in VALID_SCOPES {
            if *scope == "global" {
                continue;
            }
            let ctx = build_workspace_context(&conn, scope, "quantos bolsistas por cota?").unwrap();
            let json = serde_json::to_string(&ctx).unwrap();
            assert!(!json.contains(SENTINELA_LC_NOME), "{scope}: nome vazou");
            assert!(!json.contains(SENTINELA_LC_COTA), "{scope}: cota vazou");
            assert!(!json.contains("lc_"), "{scope}: tabela lc_* listada");
            assert!(!json.contains("MATSENTINELA"), "{scope}: matrícula vazou");
        }
        let global_prompt = crate::ai_cross_tab::build_global_system_prompt(&conn, &[]).unwrap();
        assert!(!global_prompt.contains(SENTINELA_LC_NOME), "global: nome vazou");
        assert!(!global_prompt.contains(SENTINELA_LC_COTA), "global: cota vazou");
        assert!(!global_prompt.contains("lc_"), "global: tabela lc_* listada");
        assert!(!global_prompt.contains("MATSENTINELA"), "global: matrícula vazou");
    }
}
