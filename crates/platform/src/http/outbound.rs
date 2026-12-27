use std::net::IpAddr;
use std::sync::Arc;

use acloud_base::net::{is_public, is_reachable_inside};
use acloud_outbound::{Client, Lookup, Policy, Settings, SystemLookup};
use async_trait::async_trait;
use reqwest::Certificate;

use crate::Border;

#[derive(Clone)]
pub struct Outbound {
    pub lookup: Arc<dyn Lookup>,
    pub permits: fn(IpAddr) -> bool,
    pub permits_inside: fn(IpAddr) -> bool,
    pub border: Option<Border>,
    pub trusted_roots: Vec<Vec<u8>>,
    pub port: u16,
    pub max_inline: usize,
    pub max_response: usize,
    pub held_per_app: usize,
    pub calls_per_minute: u32,
}

impl Default for Outbound {
    fn default() -> Self {
        Self {
            lookup: Arc::new(SystemLookup),
            permits: is_public,
            permits_inside: is_reachable_inside,
            border: None,
            trusted_roots: Vec::new(),
            port: 443,
            max_inline: 256 * 1024,
            max_response: 64 * 1024 * 1024,
            held_per_app: 64 * 1024 * 1024,
            calls_per_minute: 600,
        }
    }
}

#[async_trait]
impl acloud_outbound::Border for Border {
    async fn refuses(&self, found: &[IpAddr]) -> Result<bool, String> {
        Self::refuses(self, found).await
    }
}

impl Outbound {
    fn policy(&self, is_inside: bool) -> Policy {
        let policy = if is_inside {
            Policy::own_network_too().permitting(self.permits_inside)
        } else {
            Policy::public().permitting(self.permits)
        };
        let policy = policy.looked_up_by(self.lookup.clone());
        match &self.border {
            Some(border) if !is_inside => policy.bordered(Arc::new(border.clone())),
            _ => policy,
        }
    }

    pub(super) async fn allows(&self, is_inside: bool, found: &[IpAddr]) -> Result<bool, String> {
        self.policy(is_inside).allows(found).await
    }

    pub(crate) fn client(&self) -> Result<Client, reqwest::Error> {
        self.built(self.trusted()?, false)
    }

    pub(super) fn client_of_server(
        &self,
        inside: bool,
        ca: Option<&str>,
    ) -> Result<Client, reqwest::Error> {
        let roots = match ca {
            Some(ca) => Certificate::from_pem_bundle(ca.as_bytes())?,
            None => self.trusted()?,
        };
        self.built(roots, inside)
    }

    fn trusted(&self) -> Result<Vec<Certificate>, reqwest::Error> {
        self.trusted_roots
            .iter()
            .map(|der| Certificate::from_der(der))
            .collect()
    }

    fn built(&self, roots: Vec<Certificate>, is_inside: bool) -> Result<Client, reqwest::Error> {
        self.policy(is_inside).client(Settings {
            agent: "a.cloud-plugin",
            only_roots: roots,
            ..Settings::default()
        })
    }
}
