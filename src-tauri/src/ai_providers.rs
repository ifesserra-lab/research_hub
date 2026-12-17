//! ai_providers.rs — Roteador multi-provedor de IA (SEP-043).
//!
//! Suporta 12 provedores predefinidos (Google Gemini, OpenAI/ChatGPT, Anthropic Claude,
//! Mistral AI, OpenCode Zen, Groq, DeepSeek, OpenRouter, xAI/Grok, Perplexity, Ollama,
//! LM Studio) + Provedor Personalizado via 3 protocolos HTTP:
//! - `gemini`: Google Generative Language API (`generateContent`)
//! - `anthropic`: Anthropic Messages API (`x-api-key` + `anthropic-version`)
//! - `openai_compat`: Chat Completions (`/chat/completions`) compatível com OpenAI

use crate::ai_chatbot::{
    build_system_prompt_for_workspace, parse_structured_ai_response, GeminiChartProposal,
    WorkspaceAiContext,
};
use crate::error::AppError;
use crate::sync_domain::{find_ai_provider_meta, resolve_gemini_model, ResolvedAiProviderSecret};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AiProviderTestResult {
    pub ok: bool,
    pub provider_id: String,
    pub model: String,
    pub message: String,
}

fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn map_provider_http_error(provider_name: &str, status: u16, body: &str, is_local: bool) -> AppError {
    let snippet: String = body.chars().take(240).collect();
    match status {
        401 | 403 => AppError::AiChatbot(format!(
            "Chave de API inválida ou sem permissão em {provider_name} (HTTP {status}). Verifique sua credencial nas Configurações de IA."
        )),
        404 => AppError::AiChatbot(format!(
            "Modelo ou endpoint não encontrado em {provider_name} (HTTP 404). Verifique o nome do modelo e a URL base."
        )),
        429 => AppError::AiChatbot(format!(
            "Limite de requisições ou cota atingido em {provider_name} (HTTP 429). Aguarde alguns instantes ou troque de provedor no cabeçalho do chat."
        )),
        500..=599 => AppError::AiChatbot(format!(
            "Serviço {provider_name} temporariamente indisponível (HTTP {status}). Tente novamente ou alterne para outro provedor."
        )),
        _ => {
            if is_local {
                AppError::AiChatbot(format!(
                    "Falha ao comunicar com provedor local {provider_name} (HTTP {status}): {snippet}"
                ))
            } else {
                AppError::AiChatbot(format!(
                    "Erro na API de {provider_name} (HTTP {status}): {snippet}"
                ))
            }
        }
    }
}

fn map_network_error(provider_name: &str, err: &reqwest::Error, is_local: bool) -> AppError {
    if is_local {
        AppError::AiChatbot(format!(
            "Não foi possível conectar ao serviço local {provider_name}. Verifique se o servidor local (ex.: Ollama/LM Studio) está em execução e acessível. Detalhe: {err}"
        ))
    } else if err.is_timeout() {
        AppError::AiChatbot(format!(
            "Tempo limite excedido ao aguardar resposta de {provider_name}. Tente novamente ou escolha um modelo mais rápido."
        ))
    } else {
        AppError::AiChatbot(format!(
            "Falha de conexão com {provider_name}: {err}"
        ))
    }
}

/// Chama qualquer provedor configurado (Gemini, Anthropic ou OpenAI-compatível)
/// com um prompt de sistema e a mensagem do usuário, retornando o texto bruto.
pub async fn call_provider_raw_text(
    secret: &ResolvedAiProviderSecret,
    system_prompt: &str,
    user_message: &str,
) -> Result<String, AppError> {
    let base = secret.base_url.trim_end_matches('/');
    if base.is_empty() {
        return Err(AppError::AiChatbot(format!(
            "URL base não configurada para {}.",
            secret.name
        )));
    }
    let client = build_http_client();

    match secret.protocol.as_str() {
        "gemini" => {
            let api_key = secret.api_key.as_deref().ok_or_else(|| {
                AppError::AiChatbot("Chave de API do Google Gemini não configurada.".into())
            })?;
            let model = resolve_gemini_model(Some(&secret.model));
            let url = format!("{base}/models/{model}:generateContent?key={api_key}");
            let body = serde_json::json!({
                "contents": [
                    { "role": "user", "parts": [{ "text": user_message }] }
                ],
                "systemInstruction": {
                    "parts": [{ "text": system_prompt }]
                },
                "generationConfig": {
                    "temperature": 0.2,
                    "responseMimeType": "application/json"
                }
            });

            let resp = client
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| map_network_error(&secret.name, &e, secret.is_local))?;
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            if !(200..300).contains(&status) {
                return Err(map_provider_http_error(&secret.name, status, &text, secret.is_local));
            }
            let v: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| AppError::AiChatbot(format!("Resposta JSON inválida de {}: {e}", secret.name)))?;
            let raw = v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if raw.trim().is_empty() {
                return Err(AppError::AiChatbot(format!(
                    "{} retornou uma resposta vazia.",
                    secret.name
                )));
            }
            Ok(raw)
        }
        "anthropic" => {
            let api_key = secret.api_key.as_deref().ok_or_else(|| {
                AppError::AiChatbot("Chave de API do Anthropic (Claude) não configurada.".into())
            })?;
            let url = format!("{base}/messages");
            let body = serde_json::json!({
                "model": secret.model,
                "max_tokens": 4096,
                "temperature": 0.2,
                "system": system_prompt,
                "messages": [
                    { "role": "user", "content": user_message }
                ]
            });

            let resp = client
                .post(&url)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| map_network_error(&secret.name, &e, secret.is_local))?;
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            if !(200..300).contains(&status) {
                return Err(map_provider_http_error(&secret.name, status, &text, secret.is_local));
            }
            let v: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| AppError::AiChatbot(format!("Resposta JSON inválida de {}: {e}", secret.name)))?;
            let raw = v["content"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| item["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            if raw.trim().is_empty() {
                return Err(AppError::AiChatbot(format!(
                    "{} retornou uma resposta vazia.",
                    secret.name
                )));
            }
            Ok(raw)
        }
        _ => {
            // openai_compat: OpenAI, Mistral, OpenCode Zen, Groq, DeepSeek, OpenRouter, xAI, Perplexity, Ollama, LM Studio, Custom
            let url = if base.ends_with("/chat/completions") {
                base.to_string()
            } else {
                format!("{base}/chat/completions")
            };
            let body = serde_json::json!({
                "model": secret.model,
                "temperature": 0.2,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_message }
                ]
            });

            let mut req = client
                .post(&url)
                .header("content-type", "application/json")
                .json(&body);
            if let Some(key) = secret.api_key.as_deref().filter(|k| !k.trim().is_empty()) {
                req = req.header("authorization", format!("Bearer {}", key.trim()));
            }
            if secret.provider_id == "openrouter" {
                req = req
                    .header("HTTP-Referer", "https://researchhub.ifes.edu.br")
                    .header("X-Title", "ResearchHub");
            }

            let resp = req
                .send()
                .await
                .map_err(|e| map_network_error(&secret.name, &e, secret.is_local))?;
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            if !(200..300).contains(&status) {
                return Err(map_provider_http_error(&secret.name, status, &text, secret.is_local));
            }
            let v: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| AppError::AiChatbot(format!("Resposta JSON inválida de {}: {e}", secret.name)))?;
            let raw = v["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if raw.trim().is_empty() {
                return Err(AppError::AiChatbot(format!(
                    "{} retornou uma resposta vazia.",
                    secret.name
                )));
            }
            Ok(raw)
        }
    }
}

/// Chama o provedor ativo para uma aba individual (`horizon-v2`, `horizon`, `src`, `egressos`, `egressos-dados`).
pub async fn call_active_provider_for_workspace(
    secret: &ResolvedAiProviderSecret,
    ctx: &WorkspaceAiContext,
    user_message: &str,
) -> Result<(String, Vec<GeminiChartProposal>), AppError> {
    let system_prompt = build_system_prompt_for_workspace(ctx);
    let raw = call_provider_raw_text(secret, &system_prompt, user_message).await?;
    Ok(parse_structured_ai_response(&raw))
}

/// Testa a conectividade de um provedor específico (com credencial salva ou informada no modal).
pub async fn test_provider_connection(
    provider_id: &str,
    api_key: Option<String>,
    model: Option<String>,
    base_url: Option<String>,
) -> Result<AiProviderTestResult, AppError> {
    let meta = find_ai_provider_meta(provider_id).ok_or_else(|| {
        AppError::SyncConfig(format!("Provedor de IA desconhecido: '{provider_id}'."))
    })?;

    let resolved_key = api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    if meta.requires_api_key && resolved_key.is_none() {
        return Err(AppError::SyncConfig(format!(
            "Nenhuma chave de API informada ou salva para {}.",
            meta.name
        )));
    }

    let resolved_model = model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|m| {
            if meta.id == "gemini" {
                resolve_gemini_model(Some(m)).to_string()
            } else {
                m.to_string()
            }
        })
        .unwrap_or_else(|| meta.default_model.to_string());

    let resolved_base = base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(|| meta.default_base_url.to_string());

    if resolved_base.is_empty() || resolved_model.is_empty() {
        return Err(AppError::SyncConfig(format!(
            "Informe URL base e modelo válidos para testar {}.",
            meta.name
        )));
    }

    let secret = ResolvedAiProviderSecret {
        provider_id: meta.id.to_string(),
        name: meta.name.to_string(),
        protocol: meta.protocol.to_string(),
        api_key: resolved_key,
        model: resolved_model.clone(),
        base_url: resolved_base,
        supports_native_image: meta.supports_native_image,
        is_local: meta.is_local,
    };

    let _reply = call_provider_raw_text(
        &secret,
        "Responda apenas com OK em JSON: {\"status\":\"ok\"}",
        "Teste de conexão ResearchHub",
    )
    .await?;

    Ok(AiProviderTestResult {
        ok: true,
        provider_id: meta.id.to_string(),
        model: resolved_model,
        message: format!("Conexão com {} verificada com sucesso!", meta.name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_domain::AI_PROVIDER_CATALOG;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn catalogo_contem_todos_os_provedores_esperados() {
        let ids: Vec<&str> = AI_PROVIDER_CATALOG.iter().map(|p| p.id).collect();
        for expected in [
            "gemini",
            "openai",
            "anthropic",
            "mistral",
            "opencode",
            "groq",
            "deepseek",
            "openrouter",
            "xai",
            "perplexity",
            "ollama",
            "lmstudio",
            "custom",
        ] {
            assert!(ids.contains(&expected), "provedor '{expected}' ausente no catálogo");
        }
        assert_eq!(AI_PROVIDER_CATALOG.len(), 13);
    }

    #[tokio::test]
    async fn adaptador_openai_compat_funciona_para_chatgpt_mistral_opencode_e_ollama() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(header("authorization", "Bearer sk-test-key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": {
                        "content": "{\"answer_markdown\":\"Total: **42** registros.\",\"charts\":[]}"
                    }
                }]
            })))
            .mount(&server)
            .await;

        let secret = ResolvedAiProviderSecret {
            provider_id: "opencode".into(),
            name: "OpenCode Zen".into(),
            protocol: "openai_compat".into(),
            api_key: Some("sk-test-key".into()),
            model: "gpt-5-nano".into(),
            base_url: server.uri(),
            supports_native_image: false,
            is_local: false,
        };

        let raw = call_provider_raw_text(&secret, "system", "Quantos registros?")
            .await
            .unwrap();
        let (md, charts) = parse_structured_ai_response(&raw);
        assert!(md.contains("42"));
        assert!(charts.is_empty());
    }

    #[tokio::test]
    async fn adaptador_anthropic_envia_headers_claude_corretos() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/messages"))
            .and(header("x-api-key", "sk-ant-123"))
            .and(header("anthropic-version", "2023-06-01"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "content": [{ "type": "text", "text": "Resposta direta em markdown do Claude." }]
            })))
            .mount(&server)
            .await;

        let secret = ResolvedAiProviderSecret {
            provider_id: "anthropic".into(),
            name: "Anthropic (Claude)".into(),
            protocol: "anthropic".into(),
            api_key: Some("sk-ant-123".into()),
            model: "claude-3-5-sonnet-latest".into(),
            base_url: server.uri(),
            supports_native_image: false,
            is_local: false,
        };

        let raw = call_provider_raw_text(&secret, "system", "Olá")
            .await
            .unwrap();
        let (md, charts) = parse_structured_ai_response(&raw);
        assert_eq!(md, "Resposta direta em markdown do Claude.");
        assert!(charts.is_empty());
    }

    #[tokio::test]
    async fn adaptador_gemini_e_erro_401_retornam_mensagens_claras() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/models/gemini-3.8-flash:generateContent"))
            .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
            .mount(&server)
            .await;

        let res = test_provider_connection(
            "gemini",
            Some("bad-key".into()),
            Some("gemini-3.8-flash".into()),
            Some(server.uri()),
        )
        .await;
        let err = res.unwrap_err().to_string();
        assert!(err.contains("401"));
        assert!(err.contains("Google Gemini"));
    }

    #[tokio::test]
    async fn provedor_local_ollama_funciona_sem_api_key() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": { "content": "{\"status\":\"ok\"}" }
                }]
            })))
            .mount(&server)
            .await;

        let res = test_provider_connection(
            "ollama",
            None,
            Some("llama3.2".into()),
            Some(server.uri()),
        )
        .await
        .unwrap();
        assert!(res.ok);
        assert_eq!(res.provider_id, "ollama");
        assert_eq!(res.model, "llama3.2");
    }
}
