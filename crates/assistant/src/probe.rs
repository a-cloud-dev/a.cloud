use acloud_api::{AiFault, AiProviderKind, AiTestResult};
use reqwest::{Method, RequestBuilder};

use crate::providers::{MAX_PROBE_BYTES, Service};
use crate::settings::StoredAiSettings;

const MOST_MODELS: usize = 50;

struct Probe {
    path: &'static str,
    list: &'static str,
    name: &'static str,
    prefix: &'static str,
}

const fn probe_of(provider: AiProviderKind) -> Probe {
    let (path, list, name, prefix) = match provider {
        AiProviderKind::Ollama | AiProviderKind::OllamaCloud => ("/api/tags", "models", "name", ""),
        AiProviderKind::OpenAi => ("/models", "data", "id", ""),
        AiProviderKind::Anthropic => ("/v1/models", "data", "id", ""),
        AiProviderKind::Gemini => ("/v1beta/models", "models", "name", "models/"),
    };
    Probe {
        path,
        list,
        name,
        prefix,
    }
}

fn with_key(
    request: RequestBuilder,
    provider: AiProviderKind,
    key: Option<&str>,
) -> Result<RequestBuilder, AiFault> {
    let needed = || key.ok_or(AiFault::KeyMissing);
    Ok(match provider {
        AiProviderKind::Anthropic => request
            .header("x-api-key", needed()?)
            .header("anthropic-version", "2023-06-01"),
        AiProviderKind::Gemini => request.header("x-goog-api-key", needed()?),
        AiProviderKind::Ollama | AiProviderKind::OllamaCloud | AiProviderKind::OpenAi => {
            match key {
                Some(key) => request.bearer_auth(key),
                None => request,
            }
        }
    })
}

async fn models(settings: &StoredAiSettings, key: Option<&str>) -> Result<Vec<String>, AiFault> {
    let service = Service::of(settings)?;
    let probe = probe_of(settings.provider);
    let request = service.request(Method::GET, probe.path)?;
    let request = with_key(request, settings.provider, key)?;
    let answer = service.answer(request, MAX_PROBE_BYTES).await?;
    let listed = answer[probe.list].as_array().map(Vec::as_slice);
    Ok(listed
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item[probe.name].as_str())
        .map(|name| name.trim_start_matches(probe.prefix).to_owned())
        .take(MOST_MODELS)
        .collect())
}

pub async fn test_connection(settings: &StoredAiSettings, key: Option<&str>) -> AiTestResult {
    match models(settings, key).await {
        Ok(models) => AiTestResult {
            fault: None,
            models,
        },
        Err(fault) => AiTestResult {
            fault: Some(fault),
            models: Vec::new(),
        },
    }
}
