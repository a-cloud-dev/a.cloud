use std::net::IpAddr;

use acloud_outbound::Lookup;
use acloud_runtime::Failure;
use async_trait::async_trait;
use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::{RData, Record, RecordType};

use super::{UNANSWERED, records};

#[derive(Clone)]
pub(super) struct Asked {
    resolver: Result<TokioResolver, String>,
}

pub(super) struct Addresses {
    pub all: Vec<IpAddr>,
    pub ttl: u32,
}

pub(super) fn failed(error: impl std::fmt::Display) -> Failure {
    tracing::debug!(%error, "a lookup for an app failed");
    Failure::Unavailable(UNANSWERED.to_owned())
}

impl Asked {
    pub(super) fn new(resolver: Result<TokioResolver, String>) -> Self {
        Self { resolver }
    }

    pub(super) async fn addresses(&self, name: &str) -> Result<Option<Addresses>, Failure> {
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

    pub(super) async fn ask(
        &self,
        name: &str,
        kind: RecordType,
    ) -> Result<Option<Vec<Record>>, Failure> {
        let resolver = self.resolver.as_ref().map_err(failed)?;
        match resolver.lookup(format!("{name}."), kind).await {
            Ok(found) => Ok(Some(found.answers().to_vec())),
            Err(error) if error.is_no_records_found() => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }
}

#[async_trait]
impl Lookup for Asked {
    async fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        match self.addresses(host).await {
            Ok(found) => Ok(found.map_or_else(Vec::new, |found| found.all)),
            Err(failure) => Err(std::io::Error::other(format!("{failure:?}"))),
        }
    }
}
