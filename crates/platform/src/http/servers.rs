use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use acloud_core::capabilities::{
    ApprovedServer, Capabilities, CapabilityError, Invocation, RightsChanges,
};
use reqwest::Client;
use tokio::sync::{OnceCell, watch};

use super::outbound::Outbound;

const LOOK_AGAIN: Duration = Duration::from_secs(1);
const ANSWERED_WITHIN: Duration = Duration::from_secs(2);

type ServerKey = (String, u16, bool, Option<String>);
type Clients = Mutex<HashMap<ServerKey, Client>>;

#[derive(Default)]
pub(super) struct Servers {
    clients: Arc<Clients>,
    changed: Arc<watch::Sender<u64>>,
    watching: OnceCell<()>,
}

pub(super) struct Right<'a> {
    pub(super) capabilities: &'a Capabilities,
    pub(super) invocation: &'a Invocation,
    pub(super) server: Option<&'a ApprovedServer>,
}

impl Right<'_> {
    async fn still_holds(&self, server: &ApprovedServer) -> bool {
        let port = u16::try_from(server.port).unwrap_or_default();
        let asked = self
            .capabilities
            .server_at(self.invocation, &server.host, port);
        let found = tokio::time::timeout(ANSWERED_WITHIN, asked).await;
        matches!(found, Ok(Ok(Some(found))) if found == *server)
    }
}

async fn follow(
    mut changes: RightsChanges,
    clients: Weak<Clients>,
    changed: Arc<watch::Sender<u64>>,
) {
    loop {
        let next = changes.next();
        tokio::pin!(next);
        let outcome = loop {
            tokio::select! {
                outcome = &mut next => break outcome,
                () = tokio::time::sleep(LOOK_AGAIN) => {}
            }
            if clients.strong_count() == 0 {
                return;
            }
        };
        let Some(clients) = clients.upgrade() else {
            return;
        };
        changed.send_modify(|count| *count += 1);
        clients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        if let Err(error) = outcome {
            tracing::warn!(%error, "cannot follow the rights of entered servers");
            tokio::time::sleep(LOOK_AGAIN).await;
        }
    }
}

impl Servers {
    pub(super) fn changes(&self) -> u64 {
        *self.changed.borrow()
    }

    pub(super) async fn client_of(
        &self,
        capabilities: &Capabilities,
        outbound: &Outbound,
        (server, seen): (&ApprovedServer, u64),
        port: u16,
    ) -> Result<Client, CapabilityError> {
        self.watching
            .get_or_try_init(|| async {
                let changes = capabilities.rights_changes().await?;
                let clients = Arc::downgrade(&self.clients);
                tokio::spawn(follow(changes, clients, self.changed.clone()));
                Ok::<_, CapabilityError>(())
            })
            .await?;
        let key = (
            server.host.clone(),
            port,
            server.in_network,
            server.ca.clone(),
        );
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = clients.get(&key) {
            return Ok(client.clone());
        }
        let client = outbound
            .client_of_server(server.in_network, server.ca.as_deref())
            .map_err(|_| {
                CapabilityError::Invalid("the certificate authority is unusable".into())
            })?;
        if *self.changed.borrow() == seen {
            clients.insert(key, client.clone());
        }
        Ok(client)
    }

    async fn withdrawn(&self, right: &Right<'_>, server: &ApprovedServer) {
        let mut changed = self.changed.subscribe();
        loop {
            tokio::select! {
                _ = changed.changed() => {}
                () = tokio::time::sleep(LOOK_AGAIN) => {}
            }
            if !right.still_holds(server).await {
                return;
            }
        }
    }

    pub(super) async fn while_allowed<T>(
        &self,
        right: Right<'_>,
        work: impl Future<Output = Result<T, CapabilityError>>,
    ) -> Result<T, CapabilityError> {
        let Some(server) = right.server else {
            return work.await;
        };
        let done = tokio::select! {
            () = self.withdrawn(&right, server) => return Err(CapabilityError::Denied),
            done = work => done,
        };
        if right.still_holds(server).await {
            done
        } else {
            Err(CapabilityError::Denied)
        }
    }
}
