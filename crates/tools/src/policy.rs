use acloud_core::Cloud;
use serde_json::{Map, Value};

const STORED_AS: &str = "ai.settings";

pub struct Policy {
    pub allows_agents: bool,
    closed_apps: Vec<String>,
}

impl Policy {
    const fn unset() -> Self {
        Self {
            allows_agents: true,
            closed_apps: Vec::new(),
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        let stored: Map<String, Value> = serde_json::from_str(raw).ok()?;
        let mut policy = Self::unset();
        if let Some(allow) = stored.get("allowExternalMcp") {
            policy.allows_agents = allow.as_bool()?;
        }
        if let Some(apps) = stored.get("disabledApps") {
            policy.closed_apps = apps
                .as_array()?
                .iter()
                .map(|app| app.as_str().map(str::to_owned))
                .collect::<Option<_>>()?;
        }
        Some(policy)
    }

    async fn stored(cloud: &Cloud) -> acloud_base::Result<Option<String>> {
        let mut c = cloud.base.connection().await?;
        let found = acloud_base::settings(&mut c, &[STORED_AS]).await?;
        Ok(found.into_values().next())
    }

    pub async fn of(cloud: &Cloud) -> Option<Self> {
        match Self::stored(cloud).await {
            Ok(None) => Some(Self::unset()),
            Ok(Some(raw)) => Self::parse(&raw).or_else(|| {
                tracing::error!("the stored AI settings are unreadable: agents are refused");
                None
            }),
            Err(error) => {
                tracing::error!(%error, "the AI settings could not be read: agents are refused");
                None
            }
        }
    }

    #[must_use]
    pub fn without(mut self, app: &str) -> Self {
        self.closed_apps.push(app.to_owned());
        self
    }

    pub fn is_closed(&self, app: &str) -> bool {
        self.closed_apps.iter().any(|closed| closed == app)
    }
}
