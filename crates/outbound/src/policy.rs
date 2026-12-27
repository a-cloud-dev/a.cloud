use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use acloud_base::net::{is_metadata, is_public, is_reachable_inside};
use async_trait::async_trait;
use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::Refused;

const INSIDE_SUFFIXES: [&str; 5] = [".localhost", ".local", ".internal", ".localdomain", ".lan"];

#[async_trait]
pub trait Lookup: Send + Sync + 'static {
    async fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>>;
}

#[async_trait]
pub trait Border: Send + Sync + 'static {
    async fn refuses(&self, found: &[IpAddr]) -> Result<bool, String>;
}

pub struct SystemLookup;

#[async_trait]
impl Lookup for SystemLookup {
    async fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        let found = tokio::net::lookup_host((host, 0)).await?;
        Ok(found.map(|address| address.ip()).collect())
    }
}

fn is_no_metadata(ip: IpAddr) -> bool {
    !is_metadata(ip)
}

#[derive(Clone)]
pub struct Policy {
    lookup: Arc<dyn Lookup>,
    permits: fn(IpAddr) -> bool,
    border: Option<Arc<dyn Border>>,
    takes_inside_names: bool,
    pub(crate) takes_plain_http: bool,
}

impl Policy {
    fn new(permits: fn(IpAddr) -> bool, takes_inside_names: bool) -> Self {
        Self {
            lookup: Arc::new(SystemLookup),
            permits,
            border: None,
            takes_inside_names,
            takes_plain_http: false,
        }
    }

    pub fn public() -> Self {
        Self::new(is_public, false)
    }

    pub fn own_network_too() -> Self {
        Self::new(is_reachable_inside, true)
    }

    pub fn chosen_by_an_administrator() -> Self {
        Self {
            takes_plain_http: true,
            ..Self::new(is_no_metadata, true)
        }
    }

    pub fn looked_up_by(self, lookup: Arc<dyn Lookup>) -> Self {
        Self { lookup, ..self }
    }

    pub fn permitting(self, permits: fn(IpAddr) -> bool) -> Self {
        Self { permits, ..self }
    }

    pub fn bordered(self, border: Arc<dyn Border>) -> Self {
        Self {
            border: Some(border),
            ..self
        }
    }

    pub fn check(&self, raw: &str) -> Result<Url, Refused> {
        let url = Url::parse(raw.trim()).map_err(|_| Refused::Invalid)?;
        if !url.username().is_empty() || url.password().is_some() {
            return Err(Refused::Credentials);
        }
        match url.scheme() {
            "https" => {}
            "http" if self.takes_plain_http => {}
            _ => return Err(Refused::Insecure),
        }
        let host = url.host_str().ok_or(Refused::Invalid)?;
        match literal(host) {
            Some(address) if self.border.is_some() || !(self.permits)(address) => {
                Err(Refused::Inside)
            }
            Some(_) => Ok(url),
            None => self.check_name(host).map(|()| url),
        }
    }

    fn check_name(&self, host: &str) -> Result<(), Refused> {
        if self.takes_inside_names {
            return Ok(());
        }
        let name = host.trim_end_matches('.').to_ascii_lowercase();
        let is_inside =
            !name.contains('.') || INSIDE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix));
        if is_inside {
            Err(Refused::Inside)
        } else {
            Ok(())
        }
    }

    pub async fn allows(&self, found: &[IpAddr]) -> Result<bool, String> {
        if found.is_empty() || !found.iter().all(|address| (self.permits)(*address)) {
            return Ok(false);
        }
        match &self.border {
            Some(border) => border.refuses(found).await.map(|is_refused| !is_refused),
            None => Ok(true),
        }
    }

    pub async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, Refused> {
        let found = match literal(host) {
            Some(address) => vec![address],
            None => {
                self.check_name(host)?;
                let looked_up = self.lookup.lookup(host).await;
                looked_up.map_err(|error| Refused::Unresolved(error.to_string()))?
            }
        };
        if !self.allows(&found).await.map_err(Refused::Unresolved)? {
            return Err(Refused::Inside);
        }
        Ok(found
            .into_iter()
            .map(|address| SocketAddr::new(address, port))
            .collect())
    }

    pub fn resolver(&self) -> Arc<dyn Resolve> {
        Arc::new(Checked(self.clone()))
    }
}

fn literal(host: &str) -> Option<IpAddr> {
    let bare = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    bare.unwrap_or(host).parse().ok()
}

struct Checked(Policy);

impl Resolve for Checked {
    fn resolve(&self, name: Name) -> Resolving {
        let policy = self.0.clone();
        Box::pin(async move {
            let found = policy.resolve(name.as_str(), 0).await?;
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}
