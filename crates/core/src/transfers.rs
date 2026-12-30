use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use acloud_files::blobs::{BlobStream, ReadShare, ReadShares};
use futures_util::StreamExt;

use crate::servers::Servers;
use crate::{Error, Result};

const PER_ACCOUNT: usize = 32;
const PER_ADDRESS: usize = 64;

#[derive(Clone, Copy)]
struct Limits {
    account: usize,
    address: usize,
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum Reader {
    Person(i64),
    Address(String),
}

#[derive(Default)]
struct Counts {
    accounts: HashMap<i64, usize>,
    addresses: HashMap<String, usize>,
}

#[derive(Clone)]
pub struct Transfers {
    counts: Arc<Mutex<Counts>>,
    shares: Arc<ReadShares<Reader>>,
    limits: Limits,
    servers: Option<Servers>,
}

impl Default for Transfers {
    fn default() -> Self {
        Self::limited(PER_ACCOUNT, PER_ADDRESS)
    }
}

pub struct TransferGuard {
    counts: Arc<Mutex<Counts>>,
    account: Option<i64>,
    address: String,
    share: ReadShare,
}

impl TransferGuard {
    pub fn share(&self) -> ReadShare {
        self.share.clone()
    }
}

impl Transfers {
    pub fn limited(account: usize, address: usize) -> Self {
        Self {
            counts: Arc::default(),
            shares: Arc::default(),
            limits: Limits { account, address },
            servers: None,
        }
    }

    #[must_use]
    pub fn among(self, servers: Servers) -> Self {
        Self {
            servers: Some(servers),
            ..self
        }
    }

    fn limits(&self) -> Limits {
        let share = |limit| match &self.servers {
            Some(servers) => servers.share_of(limit),
            None => limit,
        };
        Limits {
            account: share(self.limits.account),
            address: share(self.limits.address),
        }
    }

    pub fn share(&self, account: Option<i64>, address: &str) -> ReadShare {
        let reader = account.map_or_else(|| Reader::Address(address.to_owned()), Reader::Person);
        self.shares.of(reader)
    }

    pub fn acquire(&self, account: Option<i64>, address: &str) -> Result<TransferGuard> {
        let limits = self.limits();
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let by_address = counts.addresses.get(address).copied().unwrap_or(0);
        let by_account = account
            .and_then(|id| counts.accounts.get(&id).copied())
            .unwrap_or(0);
        if by_address >= limits.address || by_account >= limits.account {
            return Err(Error::Throttled);
        }
        *counts.addresses.entry(address.to_owned()).or_default() += 1;
        if let Some(id) = account {
            *counts.accounts.entry(id).or_default() += 1;
        }

        Ok(TransferGuard {
            counts: Arc::clone(&self.counts),
            account,
            address: address.to_owned(),
            share: self.share(account, address),
        })
    }
}

pub fn guarded(stream: BlobStream, guard: TransferGuard) -> BlobStream {
    Box::pin(
        futures_util::stream::unfold((stream, guard), |(mut stream, guard)| async move {
            let item = stream.next().await?;
            Some((item, (stream, guard)))
        })
        .fuse(),
    )
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = counts.addresses.get_mut(&self.address) {
            *count -= 1;
            if *count == 0 {
                counts.addresses.remove(&self.address);
            }
        }
        if let Some(id) = self.account
            && let Some(count) = counts.accounts.get_mut(&id)
        {
            *count -= 1;
            if *count == 0 {
                counts.accounts.remove(&id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_and_an_address_are_capped_and_freed_on_drop() {
        let transfers = Transfers::default();
        let held: Vec<_> = (0..PER_ACCOUNT)
            .map(|_| transfers.acquire(Some(1), "10.0.0.1").expect("room"))
            .collect();

        assert!(matches!(
            transfers.acquire(Some(1), "10.0.0.2"),
            Err(Error::Throttled)
        ));
        assert!(transfers.acquire(Some(2), "10.0.0.2").is_ok());
        drop(held);
        assert!(transfers.acquire(Some(1), "10.0.0.1").is_ok());
    }

    #[test]
    fn public_transfers_count_per_address_only() {
        let transfers = Transfers::default();
        let held: Vec<_> = (0..PER_ADDRESS)
            .map(|_| transfers.acquire(None, "198.51.100.9").expect("room"))
            .collect();

        assert!(matches!(
            transfers.acquire(None, "198.51.100.9"),
            Err(Error::Throttled)
        ));
        assert!(transfers.acquire(None, "198.51.100.10").is_ok());
        drop(held);
    }
}
