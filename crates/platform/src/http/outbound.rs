use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use acloud_core::net::{is_public, is_reachable_inside};
use async_trait::async_trait;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{Certificate, Client};

#[async_trait]
pub trait Lookup: Send + Sync + 'static {
    async fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;
}

struct SystemLookup;

#[async_trait]
impl Lookup for SystemLookup {
    async fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        let found = tokio::net::lookup_host((host, 0)).await?;
        Ok(found.map(|address| address.ip()).collect())
    }
}

#[derive(Clone)]
pub struct Outbound {
    pub lookup: Arc<dyn Lookup>,
    pub permits: fn(IpAddr) -> bool,
    pub permits_inside: fn(IpAddr) -> bool,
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
            trusted_roots: Vec::new(),
            port: 443,
            max_inline: 256 * 1024,
            max_response: 64 * 1024 * 1024,
            held_per_app: 64 * 1024 * 1024,
            calls_per_minute: 600,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the host resolves to an address that is not allowed")]
pub(super) struct Refused;

struct Guard {
    lookup: Arc<dyn Lookup>,
    permits: fn(IpAddr) -> bool,
}

impl Resolve for Guard {
    fn resolve(&self, name: Name) -> Resolving {
        let (lookup, permits) = (self.lookup.clone(), self.permits);
        Box::pin(async move {
            let found = lookup.lookup(name.as_str()).await?;
            if found.is_empty() || !found.iter().all(|address| permits(*address)) {
                return Err(Box::new(Refused) as Box<dyn std::error::Error + Send + Sync>);
            }
            let addresses = found.into_iter().map(|ip| SocketAddr::new(ip, 0));
            Ok(Box::new(addresses) as Addrs)
        })
    }
}

impl Outbound {
    pub(super) fn permitted(&self, inside: bool) -> fn(IpAddr) -> bool {
        if inside {
            self.permits_inside
        } else {
            self.permits
        }
    }

    pub(crate) fn client(&self) -> Result<Client, reqwest::Error> {
        let roots = self
            .trusted_roots
            .iter()
            .map(|der| Certificate::from_der(der))
            .collect::<Result<Vec<_>, _>>()?;
        self.built(roots, self.permits)
    }

    pub(super) fn client_of_server(
        &self,
        inside: bool,
        ca: Option<&str>,
    ) -> Result<Client, reqwest::Error> {
        let Some(ca) = ca else {
            let roots = self
                .trusted_roots
                .iter()
                .map(|der| Certificate::from_der(der))
                .collect::<Result<Vec<_>, _>>()?;
            return self.built(roots, self.permitted(inside));
        };
        let own = Certificate::from_pem_bundle(ca.as_bytes())?;
        self.built(own, self.permitted(inside))
    }

    fn built(
        &self,
        roots: Vec<Certificate>,
        permits: fn(IpAddr) -> bool,
    ) -> Result<Client, reqwest::Error> {
        let builder = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .https_only(true)
            .user_agent("a.cloud-plugin")
            .dns_resolver(Arc::new(Guard {
                lookup: self.lookup.clone(),
                permits,
            }));
        if roots.is_empty() {
            builder.build()
        } else {
            builder.tls_certs_only(roots).build()
        }
    }
}
