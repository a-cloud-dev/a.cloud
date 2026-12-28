use acloud_api::{AiConfirmationPolicy, AiProviderKind, AiPublicStatus, AiSettingsView};
use acloud_base::{set_settings, settings};
use acloud_core::Cloud;
use acloud_outbound::Policy;
use serde::{Deserialize, Serialize};

pub const SETTINGS_KEY: &str = "ai.settings";

pub const AI_APPS: &[&str] = &["files"];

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

pub const fn may_stand_inside(provider: AiProviderKind) -> bool {
    matches!(provider, AiProviderKind::Ollama)
}

fn policy(provider: AiProviderKind) -> Policy {
    if may_stand_inside(provider) {
        Policy::chosen_by_an_administrator()
    } else {
        Policy::public()
    }
}

pub fn validate_endpoint(provider: AiProviderKind, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let candidate = if trimmed.is_empty() {
        default_endpoint(provider)
    } else {
        trimmed
    };
    policy(provider)
        .check(candidate)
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

    pub fn api_key(&self, open: fn(&str) -> Option<String>) -> Option<String> {
        self.sealed_api_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .and_then(open)
            .filter(|plain| !plain.is_empty())
    }

    pub fn is_app_allowed(&self, app: &str) -> bool {
        !self.disabled_apps.iter().any(|item| item == app)
    }
}

pub fn read(stored: Option<&str>) -> StoredAiSettings {
    let Some(raw) = stored else {
        return StoredAiSettings::default();
    };
    serde_json::from_str(raw).unwrap_or_else(|error| {
        tracing::error!(%error, "the stored AI settings are unreadable: AI is closed");
        StoredAiSettings::closed()
    })
}

pub async fn load(cloud: &Cloud) -> StoredAiSettings {
    match stored(cloud).await {
        Ok(stored) => read(stored.as_deref()),
        Err(error) => {
            tracing::error!(%error, "the AI settings could not be read: AI is closed");
            StoredAiSettings::closed()
        }
    }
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

pub async fn save(cloud: &Cloud, settings: &StoredAiSettings) -> acloud_base::Result<()> {
    let json = serde_json::to_string(settings).map_err(std::io::Error::from)?;
    store(cloud, &json).await
}

#[cfg(test)]
mod tests {
    use acloud_api::AiProviderKind;

    use super::validate_endpoint;

    #[test]
    fn only_a_model_of_ones_own_may_stand_inside_the_network() {
        let inside = "http://127.0.0.1:11434";

        assert!(validate_endpoint(AiProviderKind::Ollama, inside).is_ok());
        for elsewhere in [
            AiProviderKind::OllamaCloud,
            AiProviderKind::OpenAi,
            AiProviderKind::Anthropic,
            AiProviderKind::Gemini,
        ] {
            assert!(
                validate_endpoint(elsewhere, inside).is_err(),
                "{elsewhere:?}"
            );
        }
    }
}
