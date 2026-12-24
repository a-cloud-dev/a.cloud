mod names;
mod records;

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock};

use acloud_core::net::is_public;
use acloud_runtime::{Exchange, Failure, Finding, LookupKind, Records, Route};
use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::{RData, Record, RecordType};
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;

use names::{is_name, is_public_name, lowered};

const MOST_ADDRESSES: usize = 8;

pub struct Outward {
    resolver: Result<TokioResolver, String>,
    permits: fn(IpAddr) -> bool,
    trusted: OnceLock<Result<Arc<ClientConfig>, String>>,
}

impl Default for Outward {
    fn default() -> Self {
        let resolver = TokioResolver::builder_tokio().and_then(|builder| builder.build());
        Self::new(resolver.map_err(|error| error.to_string()), is_public)
    }
}

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::Unavailable(error.to_string())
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

struct Addresses {
    all: Vec<IpAddr>,
    ttl: u32,
}

impl Outward {
    pub fn new(resolver: Result<TokioResolver, String>, permits: fn(IpAddr) -> bool) -> Self {
        Self {
            resolver,
            permits,
            trusted: OnceLock::new(),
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

    pub async fn route(&self, host: &str, port: u16) -> Result<Route, Failure> {
        let host = lowered(host);
        if port == 0 || !is_public_name(&host) {
            return Err(Failure::Invalid);
        }
        let found = self.addresses(&host).await?.ok_or(Failure::Missing)?;
        let permitted: Vec<SocketAddr> = found
            .all
            .into_iter()
            .filter(|address| (self.permits)(*address))
            .take(MOST_ADDRESSES)
            .map(|address| SocketAddr::new(address, port))
            .collect();
        if permitted.is_empty() {
            return Err(Failure::Denied);
        }
        Ok(Route {
            addresses: permitted,
            server_name: host,
        })
    }

    pub async fn look_up(&self, kind: LookupKind, name: &str) -> Result<Option<Finding>, Failure> {
        if kind == LookupKind::Ptr {
            return self.names_of(name).await;
        }
        let name = lowered(name);
        if !is_name(&name) {
            return Err(Failure::Invalid);
        }
        let kind = match kind {
            LookupKind::Mx => RecordType::MX,
            LookupKind::Txt => RecordType::TXT,
            LookupKind::Tlsa => RecordType::TLSA,
            _ => return self.shown_addresses(&name).await,
        };
        let found = self.ask(&name, kind).await?;
        Ok(found.and_then(|found| records::finding(&found)))
    }

    async fn names_of(&self, address: &str) -> Result<Option<Finding>, Failure> {
        let address: IpAddr = address.parse().map_err(|_| Failure::Invalid)?;
        let address = address.to_canonical();
        if !(self.permits)(address) {
            return Err(Failure::Denied);
        }
        let found = self.ask(&names::reversed(address), RecordType::PTR).await?;
        Ok(found.and_then(|found| records::finding(&found)))
    }

    async fn shown_addresses(&self, name: &str) -> Result<Option<Finding>, Failure> {
        let Some(found) = self.addresses(name).await? else {
            return Ok(None);
        };
        let shown: Vec<String> = found
            .all
            .iter()
            .filter(|address| (self.permits)(**address) || is_list_entry(**address))
            .map(IpAddr::to_string)
            .collect();
        Ok((!shown.is_empty()).then_some(Finding {
            records: Records::Names(shown),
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
