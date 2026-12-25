use std::collections::HashMap;
use std::future::Future;
use std::sync::{Mutex, PoisonError};

use acloud_core::capabilities::{ApprovedServer, Capabilities, CapabilityError, Invocation};
use acloud_core::plugins::Standing;
use reqwest::Client;

use super::outbound::Outbound;

type ServerKey = (String, u16, bool, Option<String>);

#[derive(Default)]
struct Clients {
    revision: Option<i64>,
    of: HashMap<ServerKey, Client>,
}

#[derive(Default)]
pub(super) struct Servers(Mutex<Clients>);

pub(super) struct Entered {
    pub(super) server: ApprovedServer,
    pub(super) seen: Option<i64>,
}

pub(super) struct Right<'a> {
    pub(super) capabilities: &'a Capabilities,
    pub(super) invocation: &'a Invocation,
    pub(super) entered: Option<&'a Entered>,
}

impl Right<'_> {
    async fn holds(&self, server: &ApprovedServer) -> Result<bool, CapabilityError> {
        let port = u16::try_from(server.port).unwrap_or_default();
        let found = self
            .capabilities
            .server_at(self.invocation, &server.host, port)
            .await?;
        Ok(found.is_some_and(|found| found == *server))
    }

    async fn still_holds(&self, standing: &mut Standing, server: &ApprovedServer) -> bool {
        standing
            .confirm(|| self.holds(server))
            .await
            .unwrap_or(false)
    }

    async fn withdrawn(&self, entered: &Entered) {
        let mut standing = self.capabilities.proof().standing_since(entered.seen);
        loop {
            standing.until_in_doubt().await;
            if !self.still_holds(&mut standing, &entered.server).await {
                return;
            }
        }
    }
}

impl Servers {
    pub(super) fn client_of(
        &self,
        outbound: &Outbound,
        Entered { server, seen }: &Entered,
        port: u16,
    ) -> Result<Client, CapabilityError> {
        let key = (
            server.host.clone(),
            port,
            server.in_network,
            server.ca.clone(),
        );
        let mut clients = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if clients.revision != *seen {
            *clients = Clients {
                revision: *seen,
                of: HashMap::new(),
            };
        }
        if let Some(client) = clients.of.get(&key) {
            return Ok(client.clone());
        }
        let client = outbound
            .client_of_server(server.in_network, server.ca.as_deref())
            .map_err(|_| {
                CapabilityError::Invalid("the certificate authority is unusable".into())
            })?;
        if seen.is_some() {
            clients.of.insert(key, client.clone());
        }
        Ok(client)
    }
}

pub(super) async fn while_allowed<T>(
    right: Right<'_>,
    work: impl Future<Output = Result<T, CapabilityError>>,
) -> Result<T, CapabilityError> {
    let Some(entered) = right.entered else {
        return work.await;
    };
    let done = tokio::select! {
        () = right.withdrawn(entered) => return Err(CapabilityError::Denied),
        done = work => done,
    };
    let mut last = right.capabilities.proof().standing();
    if right.still_holds(&mut last, &entered.server).await {
        done
    } else {
        Err(CapabilityError::Denied)
    }
}
