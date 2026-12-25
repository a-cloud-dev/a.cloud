use std::sync::{LazyLock, RwLock};
use std::time::{Duration, Instant};

use acloud_api::{AiConfirmationPolicy, AiProviderKind, AiPublicStatus, AiSettingsView};
use acloud_base::{set_settings, settings};
use acloud_core::Cloud;
use serde::{Deserialize, Serialize};

use crate::identity::ssrf::NetworkPolicy;
use crate::identity::vault;

pub const SETTINGS_KEY: &str = "ai.settings";
const CACHE_TTL: Duration = Duration::from_secs(30);

pub const AI_APPS: &[&str] = &["files"];

static CACHE: LazyLock<RwLock<Option<(Instant, StoredAiSettings)>>> =
    LazyLock::new(|| RwLock::new(None));

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAiSettings {
    pub enabled: bool,
    pub provider: AiProviderKind,
    pub endpoint: String,
    pub model: String,
    pub sealed_api_key: Option<String>,
    pub confirmation: AiConfirmationPolicy,
    pub disabled_apps: Vec<String>,
    pub allow_external_mcp: bool,
    pub max_steps: u32,
}

impl Default for StoredAiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: AiProviderKind::Ollama,
            endpoint: default_endpoint(AiProviderKind::Ollama).to_owned(),
            model: "qwen2.5:14b".to_owned(),
            sealed_api_key: None,
            confirmation: AiConfirmationPolicy::WriteOnly,
            disabled_apps: Vec::new(),
            allow_external_mcp: true,
            max_steps: 6,
        }
    }
}

pub fn default_endpoint(provider: AiProviderKind) -> &'static str {
    match provider {
        AiProviderKind::Ollama => "http://127.0.0.1:11434",
        AiProviderKind::OllamaCloud => "https://ollama.com",
        AiProviderKind::OpenAi => "https://api.openai.com/v1",
        AiProviderKind::Anthropic => "https://api.anthropic.com",
        AiProviderKind::Gemini => "https://generativelanguage.googleapis.com",
    }
}

pub fn network_policy(provider: AiProviderKind) -> NetworkPolicy {
    NetworkPolicy {
        allow_private: matches!(provider, AiProviderKind::Ollama),
    }
}

pub fn validate_endpoint(provider: AiProviderKind, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let candidate = if trimmed.is_empty() {
        default_endpoint(provider)
    } else {
        trimmed
    };
    network_policy(provider)
        .check_url(candidate)
        .map_err(|error| error.to_string())?;
    Ok(candidate.to_owned())
}

pub fn validate_model(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 128
        && !trimmed.contains("..")
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ':' | '@'));
    if !valid {
        return Err("invalid model name".to_owned());
    }
    Ok(trimmed.to_owned())
}

impl StoredAiSettings {
    fn closed() -> Self {
        Self {
            disabled_apps: AI_APPS.iter().map(|&app| app.to_owned()).collect(),
            allow_external_mcp: false,
            ..Self::default()
        }
    }

    pub fn view(&self) -> AiSettingsView {
        AiSettingsView {
            enabled: self.enabled,
            provider: self.provider,
            endpoint: self.endpoint.clone(),
            model: self.model.clone(),
            has_api_key: self
                .sealed_api_key
                .as_deref()
                .is_some_and(|s| !s.is_empty()),
            confirmation: self.confirmation,
            disabled_apps: self.disabled_apps.clone(),
            allow_external_mcp: self.allow_external_mcp,
            max_steps: self.max_steps,
        }
    }

    pub fn public_status(&self) -> AiPublicStatus {
        AiPublicStatus {
            enabled: self.enabled,
            provider: self.provider,
            model: self.model.clone(),
            confirmation: self.confirmation,
            disabled_apps: self.disabled_apps.clone(),
        }
    }

    pub fn api_key(&self) -> Option<String> {
        self.sealed_api_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .and_then(|sealed| vault::open(sealed).ok())
            .filter(|plain| !plain.is_empty())
    }

    pub fn is_app_allowed(&self, app: &str) -> bool {
        !self.disabled_apps.iter().any(|item| item == app)
    }
}

pub async fn load(cloud: &Cloud) -> StoredAiSettings {
    let now = Instant::now();
    if let Ok(guard) = CACHE.read()
        && let Some((at, cached)) = guard.as_ref()
        && now.duration_since(*at) < CACHE_TTL
    {
        return cached.clone();
    }
    let loaded = match stored(cloud).await {
        Ok(None) => StoredAiSettings::default(),
        Ok(Some(raw)) => match serde_json::from_str(&raw) {
            Ok(stored) => stored,
            Err(error) => {
                tracing::error!(%error, "the stored AI settings are unreadable: AI is closed");
                return StoredAiSettings::closed();
            }
        },
        Err(error) => {
            tracing::error!(%error, "the AI settings could not be read: AI is closed");
            return StoredAiSettings::closed();
        }
    };
    if let Ok(mut guard) = CACHE.write() {
        *guard = Some((now, loaded.clone()));
    }
    loaded
}

pub async fn stored(cloud: &Cloud) -> acloud_base::Result<Option<String>> {
    let mut c = cloud.base.connection().await?;
    let found = settings(&mut c, &[SETTINGS_KEY]).await?;
    Ok(found.into_values().next())
}

async fn store(cloud: &Cloud, json: &str) -> acloud_base::Result<()> {
    let mut tx = cloud.base.begin();
    set_settings(&mut tx, &[(SETTINGS_KEY, Some(json))]).await?;
    tx.commit().await
}

pub async fn save(cloud: &Cloud, settings: &StoredAiSettings) -> laravel::Result<()> {
    let json =
        serde_json::to_string(settings).map_err(|error| laravel::Error::msg(error.to_string()))?;
    store(cloud, &json)
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    if let Ok(mut guard) = CACHE.write() {
        *guard = Some((Instant::now(), settings.clone()));
    }
    Ok(())
}

pub fn seal_key(plain: &str) -> laravel::Result<String> {
    vault::seal(plain)
}
