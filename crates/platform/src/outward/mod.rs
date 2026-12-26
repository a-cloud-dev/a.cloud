mod border;
mod names;
mod records;
mod surroundings;

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock};

use acloud_rights::zones::ZoneSnapshot;
use acloud_base::net::{innermost, is_public};
use acloud_runtime::{Exchange, Failure, Finding, LookupKind, Records, Route};
use hickory_resolver::TokioResolver;
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::{RData, Record, RecordType};
use hickory_resolver::system_conf::read_system_conf;
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;

pub use border::Border;
use names::{is_name, is_public_name, is_within, lowered};
use surroundings::Near;
pub use surroundings::Surroundings;
use surroundings::of_this_machine;

const MOST_ADDRESSES: usize = 8;
const MOST_NAMES: usize = 8;
const UNANSWERED: &str = "the names of the internet cannot be asked right now";

pub struct Outward {
    resolver: Result<TokioResolver, String>,
    permits: fn(IpAddr) -> bool,
    surroundings: Option<Surroundings>,
    own_domains: Vec<String>,
    trusted: OnceLock<Result<Arc<ClientConfig>, String>>,
}

fn own_resolver() -> Result<(TokioResolver, Vec<String>), String> {
    let (config, options) = read_system_conf().map_err(|error| error.to_string())?;
    let own_domains = config
        .search()
        .iter()
        .chain(config.domain())
        .map(|name| lowered(&name.to_ascii()))
        .filter(|name| !name.is_empty())
        .collect();
    let resolver = TokioResolver::builder_with_config(config, TokioRuntimeProvider::default())
        .with_options(options)
        .build();
    let resolver = resolver.map_err(|error| error.to_string())?;
    Ok((resolver, own_domains))
}

fn failed(error: impl std::fmt::Display) -> Failure {
    tracing::debug!(%error, "a lookup for an app failed");
    Failure::Unavailable(UNANSWERED.to_owned())
}

fn with_public_roots() -> Result<Arc<ClientConfig>, String> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(BuilderVerifierExt::with_platform_verifier)
        .map_err(|error| error.to_string())?
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn is_list_entry(address: IpAddr) -> bool {
    address.is_ipv4() && address.is_loopback()
}

fn is_beside(near: Option<&Near>, zones: &ZoneSnapshot, address: IpAddr) -> bool {
    let is_near = |near: &Near| near.holds(address) || near.holds(innermost(address));
    zones.is_refused(address) || near.is_some_and(is_near)
}

struct Addresses {
    all: Vec<IpAddr>,
    ttl: u32,
}

impl Outward {
    pub fn new(resolver: Result<TokioResolver, String>, permits: fn(IpAddr) -> bool) -> Self {
        Self {
            resolver,
            permits,
            surroundings: None,
            own_domains: Vec::new(),
            trusted: OnceLock::new(),
        }
    }

    pub fn of_server(public_name: Option<&str>) -> Self {
        let (resolver, own_domains) = match own_resolver() {
            Ok((resolver, own_domains)) => (Ok(resolver), own_domains),
            Err(error) => (Err(error), Vec::new()),
        };
        let own_name = public_name.map(lowered).filter(|name| name.contains('.'));
        Self::new(resolver, is_public)
            .beside(Surroundings::new(of_this_machine, own_name))
            .within(own_domains)
    }

    pub fn beside(self, surroundings: Surroundings) -> Self {
        Self {
            surroundings: Some(surroundings),
            ..self
        }
    }

    pub fn within(self, own_domains: Vec<String>) -> Self {
        Self {
            own_domains,
            ..self
        }
    }

    pub fn trusting(self, config: Arc<ClientConfig>) -> Self {
        Self {
            trusted: OnceLock::from(Ok(config)),
            ..self
        }
    }

    pub fn trusted(&self) -> Result<Arc<ClientConfig>, String> {
        self.trusted.get_or_init(with_public_roots).clone()
    }

    async fn near(&self) -> Result<Option<Arc<Near>>, Failure> {
        let Some(surroundings) = &self.surroundings else {
            return Ok(None);
        };
        let asked = async |name: &str| match name.parse() {
            Ok(address) => Ok(vec![address]),
            Err(_) => {
                let found = self.addresses(name).await;
                found.map(|found| found.map_or_else(Vec::new, |found| found.all))
            }
        };
        let near = surroundings
            .near(async |name| asked(name).await.map_err(|failure| format!("{failure:?}")));
        near.await.map(Some).map_err(failed)
    }

    async fn outside(
        &self,
        found: Vec<IpAddr>,
        zones: &ZoneSnapshot,
    ) -> Result<Vec<IpAddr>, Failure> {
        let near = self.near().await?;
        let is_outside = |address: &IpAddr| {
            (self.permits)(*address) && !is_beside(near.as_deref(), zones, *address)
        };
        Ok(found.into_iter().filter(is_outside).collect())
    }

    async fn refuses(&self, found: &[IpAddr], zones: &ZoneSnapshot) -> Result<bool, Failure> {
        let near = self.near().await?;
        let mut found = found.iter();
        Ok(found.any(|address| is_beside(near.as_deref(), zones, *address)))
    }

    async fn is_inside(&self, name: &str) -> Result<bool, Failure> {
        if !self.own_domains.iter().any(|own| is_within(name, own)) {
            return Ok(false);
        }
        let found = self.addresses(name).await?;
        Ok(found.is_some_and(|found| !found.all.into_iter().all(self.permits)))
    }

    pub async fn route(
        &self,
        host: &str,
        port: u16,
        zones: &ZoneSnapshot,
    ) -> Result<Route, Failure> {
        let host = lowered(host);
        if port == 0 || !is_public_name(&host) {
            return Err(Failure::Invalid);
        }
        let found = self.addresses(&host).await?.ok_or(Failure::Missing)?;
        let outside = self.outside(found.all, zones).await?;
        if outside.is_empty() {
            tracing::info!(%host, "an app was kept from an address of this server or its network");
            return Err(Failure::Missing);
        }
        let addresses = outside.into_iter().take(MOST_ADDRESSES);
        Ok(Route {
            addresses: addresses
                .map(|address| SocketAddr::new(address, port))
                .collect(),
            server_name: host,
        })
    }

    pub async fn look_up(
        &self,
        kind: LookupKind,
        name: &str,
        zones: &ZoneSnapshot,
    ) -> Result<Option<Finding>, Failure> {
        if kind == LookupKind::Ptr {
            return self.names_of(name, zones).await;
        }
        let name = lowered(name);
        if !is_name(&name) {
            return Err(Failure::Invalid);
        }
        if kind == LookupKind::Txt && self.is_inside(&name).await? {
            return Err(Failure::Denied);
        }
        let kind = match kind {
            LookupKind::Mx => RecordType::MX,
            LookupKind::Txt => RecordType::TXT,
            LookupKind::Tlsa => RecordType::TLSA,
            _ => return self.shown_addresses(&name, zones).await,
        };
        let found = self.ask(&name, kind).await?;
        Ok(found.and_then(|found| records::finding(&found)))
    }

    async fn names_of(
        &self,
        address: &str,
        zones: &ZoneSnapshot,
    ) -> Result<Option<Finding>, Failure> {
        let address: IpAddr = address.parse().map_err(|_| Failure::Invalid)?;
        let address = innermost(address);
        if self.outside(vec![address], zones).await?.is_empty() {
            return Ok(None);
        }
        let Some(found) = self.ask(&names::reversed(address), RecordType::PTR).await? else {
            return Ok(None);
        };
        let mut told = Vec::new();
        for record in found.into_iter().take(MOST_NAMES) {
            let RData::PTR(name) = &record.data else {
                continue;
            };
            let name = lowered(&name.to_ascii());
            if is_name(&name) && !self.is_inside(&name).await? {
                told.push(record);
            }
        }
        Ok(records::finding(&told))
    }

    async fn shown_addresses(
        &self,
        name: &str,
        zones: &ZoneSnapshot,
    ) -> Result<Option<Finding>, Failure> {
        let Some(found) = self.addresses(name).await? else {
            return Ok(None);
        };
        let (listed, others): (Vec<IpAddr>, Vec<IpAddr>) =
            found.all.into_iter().partition(|one| is_list_entry(*one));
        let mut shown = self.outside(others, zones).await?;
        shown.extend(listed);
        Ok((!shown.is_empty()).then(|| Finding {
            records: Records::Names(shown.iter().map(IpAddr::to_string).collect()),
            ttl: found.ttl,
            is_authentic: false,
        }))
    }

    async fn addresses(&self, name: &str) -> Result<Option<Addresses>, Failure> {
        let (old, new) = tokio::join!(
            self.ask(name, RecordType::A),
            self.ask(name, RecordType::AAAA)
        );
        let records: Vec<Record> = match (old, new) {
            (Ok(None), Ok(None)) => return Ok(None),
            (Ok(Some(old)), Ok(Some(new))) => old.into_iter().chain(new).collect(),
            (Ok(Some(found)), _) | (_, Ok(Some(found))) => found,
            (Err(failure), _) | (_, Err(failure)) => return Err(failure),
        };
        let all: Vec<IpAddr> = records
            .iter()
            .filter_map(|record| match &record.data {
                RData::A(address) => Some(IpAddr::V4(address.0)),
                RData::AAAA(address) => Some(IpAddr::V6(address.0).to_canonical()),
                _ => None,
            })
            .collect();
        let ttl = records::shortest(&records);
        Ok((!all.is_empty()).then_some(Addresses { all, ttl }))
    }

    async fn ask(&self, name: &str, kind: RecordType) -> Result<Option<Vec<Record>>, Failure> {
        let resolver = self.resolver.as_ref().map_err(failed)?;
        match resolver.lookup(format!("{name}."), kind).await {
            Ok(found) => Ok(Some(found.answers().to_vec())),
            Err(error) if error.is_no_records_found() => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }
}

pub(super) fn sorted(mut found: Vec<Exchange>) -> Records {
    let mixer = std::collections::hash_map::RandomState::new();
    let is_nowhere = |one: &Exchange| one.host.is_empty();
    if found.iter().all(is_nowhere) {
        return Records::NoExchange;
    }
    found.retain(|one| !is_nowhere(one));
    found.sort_by_cached_key(|one| {
        let order = std::hash::BuildHasher::hash_one(&mixer, &one.host);
        (one.preference, order)
    });
    Records::Exchanges(found)
}
