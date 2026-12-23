mod outbound;
mod request;
mod respond;
mod send;

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_core::capabilities::{
    ApprovedServer, CallBlobs, Capabilities, CapabilityError, Invocation,
};
use acloud_runtime::{Fault, Val};
use reqwest::Client;

pub use outbound::{Lookup, Outbound};

use crate::convert::malformed;
use crate::fault;

const MAX_CALLS_PER_INVOCATION: u32 = 32;
const WINDOW: Duration = Duration::from_secs(60);

type ServerKey = (String, u16, bool, Option<String>);
type Windows = HashMap<(String, String), (Instant, u32)>;

pub(crate) struct Gateway {
    outbound: Outbound,
    client: Client,
    windows: Mutex<Windows>,
    servers: Mutex<HashMap<ServerKey, Client>>,
}

impl Gateway {
    pub(crate) fn new(outbound: Outbound) -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: outbound.client()?,
            outbound,
            windows: Mutex::default(),
            servers: Mutex::default(),
        })
    }

    fn client_of(&self, server: &ApprovedServer, port: u16) -> Result<Client, CapabilityError> {
        let key = (
            server.host.clone(),
            port,
            server.in_network,
            server.ca.clone(),
        );
        let mut clients = self.servers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = clients.get(&key) {
            return Ok(client.clone());
        }
        let client = self
            .outbound
            .client_of_server(server.in_network, server.ca.as_deref())
            .map_err(|_| {
                CapabilityError::Invalid("the certificate authority is unusable".into())
            })?;
        clients.insert(key, client.clone());
        Ok(client)
    }

    fn admit(&self, invocation: &Invocation, used: &mut u32) -> Result<(), CapabilityError> {
        *used += 1;
        if *used > MAX_CALLS_PER_INVOCATION {
            return Err(CapabilityError::Limit(
                "32 requests in one call at most".into(),
            ));
        }
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        windows.retain(|_, (since, _)| since.elapsed() < WINDOW);
        let key = (invocation.tenant.clone(), invocation.plugin.clone());
        let (_, count) = windows.entry(key).or_insert((Instant::now(), 0));
        if *count >= self.outbound.calls_per_minute {
            return Err(CapabilityError::Limit(
                "too many requests in a minute".into(),
            ));
        }
        *count += 1;
        Ok(())
    }
}

pub(crate) struct Exchange<'a> {
    pub(crate) capabilities: &'a Capabilities,
    pub(crate) invocation: &'a Invocation,
    pub(crate) blobs: &'a mut CallBlobs,
    pub(crate) used: &'a mut u32,
}

impl Gateway {
    pub(crate) async fn call(
        &self,
        exchange: Exchange<'_>,
        function: &str,
        args: &[Val],
    ) -> Result<Option<Val>, Fault> {
        let ("send", [wanted]) = (function, args) else {
            return Err(malformed());
        };
        let request = request::Request::parse(wanted)?;
        self.send(exchange, request).await.map(Some).map_err(fault)
    }
}
