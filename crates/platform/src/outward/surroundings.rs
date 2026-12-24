use std::io;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ipnet::IpNet;
use nix::ifaddrs::getifaddrs;
use nix::sys::socket::SockaddrStorage;
use tokio::sync::Mutex;

const FRESH: Duration = Duration::from_secs(60);

pub type Interfaces = fn() -> io::Result<Vec<IpNet>>;

struct Known {
    interfaces: Vec<IpNet>,
    own: Vec<IpAddr>,
    since: Instant,
}

pub struct Surroundings {
    interfaces: Interfaces,
    own_name: Option<String>,
    known: Mutex<Option<Arc<Near>>>,
}

pub(super) struct Near(Known);

impl Near {
    pub(super) fn holds(&self, address: IpAddr) -> bool {
        self.0.own.contains(&address) || self.0.interfaces.iter().any(|on| on.contains(&address))
    }
}

fn plain(address: Option<SockaddrStorage>) -> Option<IpAddr> {
    let address = address?;
    let old = address.as_sockaddr_in().map(|found| IpAddr::V4(found.ip()));
    old.or_else(|| address.as_sockaddr_in6().map(|new| IpAddr::V6(new.ip())))
}

pub fn of_this_machine() -> io::Result<Vec<IpNet>> {
    let mut found = Vec::new();
    for one in getifaddrs()? {
        let Some(address) = plain(one.address) else {
            continue;
        };
        let network = plain(one.netmask)
            .and_then(|mask| IpNet::with_netmask(address, mask).ok())
            .filter(|network| network.prefix_len() > 0);
        found.push(IpNet::from(address));
        found.extend(network);
        found.extend(plain(one.destination).map(IpNet::from));
    }
    Ok(found)
}

impl Surroundings {
    pub fn new(interfaces: Interfaces, own_name: Option<String>) -> Self {
        Self {
            interfaces,
            own_name,
            known: Mutex::new(None),
        }
    }

    pub(super) async fn near<E: std::fmt::Display>(
        &self,
        addresses_of: impl AsyncFnOnce(&str) -> Result<Vec<IpAddr>, E>,
    ) -> Result<Arc<Near>, String> {
        let mut known = self.known.lock().await;
        if let Some(near) = known.as_ref().filter(|near| near.0.since.elapsed() < FRESH) {
            return Ok(near.clone());
        }
        let interfaces = (self.interfaces)().map_err(|error| error.to_string())?;
        let own = match &self.own_name {
            None => Vec::new(),
            Some(name) => match (addresses_of(name).await, known.as_ref()) {
                (Ok(found), _) => found,
                (Err(_), Some(before)) => before.0.own.clone(),
                (Err(error), None) => return Err(error.to_string()),
            },
        };
        let near = Arc::new(Near(Known {
            interfaces,
            own,
            since: Instant::now(),
        }));
        *known = Some(near.clone());
        Ok(near)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_machine_names_its_own_addresses() {
        let found = of_this_machine().unwrap();
        let home: IpAddr = "127.0.0.1".parse().unwrap();
        assert!(found.iter().any(|on| on.contains(&home)));
        assert!(found.iter().all(|on| on.prefix_len() > 0));
    }
}
