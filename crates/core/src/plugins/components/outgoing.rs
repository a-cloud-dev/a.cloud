use std::collections::HashMap;

use super::super::Plugins;

pub(super) const ANYWHERE: &str = "outbound-any";
pub(super) const SOMEWHERE: &str = "outbound";
pub(super) const LOOKUPS: &str = "lookups";
const ALLOWED: &str = include_str!("../../../sql/plugins/component_allowed_outgoing.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutgoingRight {
    pub capability: &'static str,
    pub resource: Option<String>,
}

impl OutgoingRight {
    pub fn anywhere(port: u16) -> Self {
        Self {
            capability: ANYWHERE,
            resource: Some(port.to_string()),
        }
    }

    pub fn somewhere(host: &str, port: u16) -> Self {
        Self {
            capability: SOMEWHERE,
            resource: Some(format!("{host}:{port}")),
        }
    }

    pub fn lookups() -> Self {
        Self {
            capability: LOOKUPS,
            resource: None,
        }
    }
}

#[derive(Clone, Debug, sqlx::FromRow)]
struct Allowed {
    plugin_id: String,
    digest: String,
    capability: String,
    name: String,
    host: String,
    port: i32,
}

#[derive(Clone, Debug, Default)]
pub struct AllowedOutgoing(Vec<Allowed>);

fn fits(pattern: &str, host: &str) -> bool {
    match pattern.strip_prefix('*') {
        Some(below) => host.len() > below.len() && host.ends_with(below),
        None => pattern == host,
    }
}

impl AllowedOutgoing {
    pub fn is_for(&self, digest: &str) -> bool {
        self.0.iter().all(|allowed| allowed.digest == digest)
    }

    pub fn may_connect(&self, name: &str, host: &str, port: u16) -> bool {
        let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
        self.0.iter().any(|allowed| {
            allowed.name == name
                && allowed.port == i32::from(port)
                && match allowed.capability.as_str() {
                    ANYWHERE => true,
                    SOMEWHERE => fits(&allowed.host, &host),
                    _ => false,
                }
        })
    }

    pub fn may_look_up(&self) -> bool {
        self.0.iter().any(|allowed| allowed.capability == LOOKUPS)
    }
}

impl Plugins {
    pub async fn allowed_outgoing(
        &self,
        scope: &str,
        plugins: &[&str],
    ) -> crate::Result<HashMap<String, AllowedOutgoing>> {
        let found: Vec<Allowed> = sqlx::query_as(ALLOWED)
            .bind(scope)
            .bind(plugins)
            .fetch_all(&self.db)
            .await?;
        let mut allowed: HashMap<String, AllowedOutgoing> = HashMap::new();
        for one in found {
            let of_plugin = allowed.entry(one.plugin_id.clone()).or_default();
            of_plugin.0.push(one);
        }
        Ok(allowed)
    }
}

#[cfg(test)]
mod tests {
    use super::fits;

    #[test]
    fn a_pattern_fits_only_names_below_it() {
        assert!(fits("*.example.org", "mx.example.org"));
        assert!(fits("*.example.org", "a.b.example.org"));
        assert!(!fits("*.example.org", "example.org"));
        assert!(!fits("*.example.org", ".example.org"));
        assert!(!fits("*.example.org", "evilexample.org"));
        assert!(!fits("*.example.org", "example.org.evil.test"));
        assert!(fits("api.example.org", "api.example.org"));
        assert!(!fits("api.example.org", "x.api.example.org"));
    }
}
