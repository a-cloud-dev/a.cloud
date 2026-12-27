use acloud_api::{AiProviderKind, AiTestResult};
use acloud_outbound::Client;
use laravel::http::client::reqwest::{self, Method};

use crate::ai::providers::{MAX_PROBE_BYTES, client_for, send_json_capped};
use crate::ai::settings::{StoredAiSettings, validate_endpoint};

struct ProbeSpec {
    url: String,
    list_key: &'static str,
    field_key: &'static str,
    strip_prefix: &'static str,
    label: &'static str,
    limit: usize,
}

fn fail(message: String) -> AiTestResult {
    AiTestResult {
        ok: false,
        message,
        models: Vec::new(),
    }
}

pub async fn test_connection(settings: &StoredAiSettings) -> AiTestResult {
    let client = match client_for(settings.provider) {
        Ok(client) => client,
        Err(error) => return fail(error),
    };
    let base = match validate_endpoint(settings.provider, &settings.endpoint) {
        Ok(base) => base,
        Err(error) => return fail(error),
    };
    let key = settings.api_key();
    let (req, spec) = match build_probe(client, settings.provider, &base, key.as_deref()) {
        Ok(pair) => pair,
        Err(message) => return fail(message),
    };
    match send_json_capped(req, MAX_PROBE_BYTES, spec.label).await {
        Ok(body) => {
            let models = body[spec.list_key]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| item[spec.field_key].as_str())
                        .map(|name| name.trim_start_matches(spec.strip_prefix).to_owned())
                        .take(spec.limit)
                        .collect()
                })
                .unwrap_or_default();
            AiTestResult {
                ok: true,
                message: format!("Connected to {}", spec.label),
                models,
            }
        }
        Err(error) => fail(error),
    }
}

fn get(client: &Client, url: &str) -> Result<reqwest::RequestBuilder, String> {
    client
        .request(Method::GET, url)
        .map_err(|error| error.to_string())
}

fn bearer_get(
    client: &Client,
    url: &str,
    key: Option<&str>,
) -> Result<reqwest::RequestBuilder, String> {
    let req = get(client, url)?;
    Ok(match key {
        Some(token) => req.bearer_auth(token),
        None => req,
    })
}

fn build_probe(
    client: &Client,
    provider: AiProviderKind,
    base: &str,
    key: Option<&str>,
) -> Result<(reqwest::RequestBuilder, ProbeSpec), String> {
    match provider {
        AiProviderKind::Ollama | AiProviderKind::OllamaCloud => {
            let spec = ProbeSpec {
                url: format!("{base}/api/tags"),
                list_key: "models",
                field_key: "name",
                strip_prefix: "",
                label: "Ollama",
                limit: 50,
            };
            Ok((bearer_get(client, &spec.url, key)?, spec))
        }
        AiProviderKind::OpenAi => {
            let spec = ProbeSpec {
                url: format!("{base}/models"),
                list_key: "data",
                field_key: "id",
                strip_prefix: "",
                label: "OpenAI-compatible API",
                limit: 50,
            };
            Ok((bearer_get(client, &spec.url, key)?, spec))
        }
        AiProviderKind::Anthropic => {
            let token = key.ok_or_else(|| "API key is required for Anthropic".to_owned())?;
            let spec = ProbeSpec {
                url: format!("{base}/v1/models"),
                list_key: "data",
                field_key: "id",
                strip_prefix: "",
                label: "Anthropic",
                limit: 40,
            };
            let req = get(client, &spec.url)?
                .header("x-api-key", token)
                .header("anthropic-version", "2023-06-01");
            Ok((req, spec))
        }
        AiProviderKind::Gemini => {
            let token = key.ok_or_else(|| "API key is required for Gemini".to_owned())?;
            let spec = ProbeSpec {
                url: format!("{base}/v1beta/models"),
                list_key: "models",
                field_key: "name",
                strip_prefix: "models/",
                label: "Gemini",
                limit: 40,
            };
            Ok((
                get(client, &spec.url)?.header("x-goog-api-key", token),
                spec,
            ))
        }
    }
}
