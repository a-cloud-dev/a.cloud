use acloud_api::{AiConfirmationPolicy, AiProviderKind};
use acloud_assistant::settings::{
    AI_APPS, StoredAiSettings, load, save, stored, validate_endpoint, validate_model,
};
use acloud_assistant::test_connection;
use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::{Failure, Result};
use crate::identity::vault;
use crate::support::Account;
use crate::support::props::lazy_page;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct AiConfigInput {
    enabled: bool,
    #[validate(required.message("required"))]
    provider: String,
    #[serde(default)]
    endpoint: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    clear_api_key: bool,
    #[validate(required.message("required"))]
    confirmation: String,
    #[serde(default)]
    disabled_apps: Vec<String>,
    allow_external_mcp: bool,
    #[serde(default)]
    max_steps: Option<u32>,
}

fn parse_provider(raw: &str) -> AiProviderKind {
    match raw {
        "ollama_cloud" => AiProviderKind::OllamaCloud,
        "open_ai" => AiProviderKind::OpenAi,
        "anthropic" => AiProviderKind::Anthropic,
        "gemini" => AiProviderKind::Gemini,
        _ => AiProviderKind::Ollama,
    }
}

fn parse_confirmation(raw: &str) -> AiConfirmationPolicy {
    match raw {
        "always" => AiConfirmationPolicy::Always,
        "never" => AiConfirmationPolicy::Never,
        _ => AiConfirmationPolicy::WriteOnly,
    }
}

fn build_stored(existing: &StoredAiSettings, input: AiConfigInput) -> Result<StoredAiSettings> {
    let provider = parse_provider(&input.provider);
    let confirmation = parse_confirmation(&input.confirmation);
    let endpoint = validate_endpoint(provider, input.endpoint.as_deref().unwrap_or_default())
        .map_err(|reason| Failure::invalid("endpoint", reason))?;
    let is_same_service = provider == existing.provider && endpoint == existing.endpoint;
    let sealed_api_key = if input.clear_api_key {
        None
    } else if let Some(plain) = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(vault::seal(plain)?)
    } else {
        existing.sealed_api_key.clone().filter(|_| is_same_service)
    };
    let raw_model = input.model.as_deref().unwrap_or_default().trim();
    let model = if raw_model.is_empty() && !input.enabled {
        String::new()
    } else {
        validate_model(raw_model).map_err(|reason| Failure::invalid("model", reason))?
    };
    let disabled_apps = input
        .disabled_apps
        .into_iter()
        .filter(|app| AI_APPS.contains(&app.as_str()))
        .collect();
    Ok(StoredAiSettings {
        enabled: input.enabled,
        provider,
        endpoint,
        model,
        sealed_api_key,
        confirmation,
        disabled_apps,
        allow_external_mcp: input.allow_external_mcp,
        max_steps: input.max_steps.unwrap_or(existing.max_steps).clamp(1, 10),
    })
}

pub async fn show(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Ai",
        lazy_page(&["settings"], ai_data(Cloud::clone(&cloud))),
    ))
}

async fn ai_data(cloud: Cloud) -> Result<Value> {
    let settings = load(&cloud).await.view();
    Ok(json!({ "settings": settings }))
}

pub async fn update(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<AiConfigInput>,
) -> Result<Redirect> {
    stored(&cloud).await?;
    let existing = load(&cloud).await;
    let next = build_stored(&existing, input)?;
    save(&cloud, &next).await?;

    Ok(Redirect::back())
}

pub async fn test(
    Authenticated(_account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    let loaded = load(&cloud).await;
    let key = loaded.api_key(vault::opened);
    inertia::flash("aiTest", test_connection(&loaded, key.as_deref()).await)?;

    Ok(Redirect::back())
}
