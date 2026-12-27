use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use crate::{ApprovedServer, Host};
use acloud_base::rights::{Proof, Standing};
use acloud_outbound::Client;
use acloud_rights::{Call as Invocation, Error as CapabilityError};

use super::outbound::Outbound;

type ServerKey = (String, u16, bool, Option<String>);

#[derive(Default)]
struct Clients {
    revision: Option<i64>,
    of: HashMap<ServerKey, Client>,
    public: Option<Client>,
}

#[derive(Default)]
pub(super) struct Servers(Arc<Mutex<Clients>>);

fn locked(clients: &Mutex<Clients>) -> MutexGuard<'_, Clients> {
    clients.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn close_when_in_doubt(kept: Weak<Mutex<Clients>>, proof: Proof, revision: i64) {
    proof.standing_since(Some(revision)).until_in_doubt().await;
    let Some(kept) = kept.upgrade() else {
        return;
    };
    let mut clients = locked(&kept);
    if clients.revision == Some(revision) {
        *clients = Clients::default();
    }
}

pub(super) enum Reached {
    Entered(ApprovedServer),
    Public(String),
}

impl Reached {
    pub(super) const fn entered(&self) -> Option<&ApprovedServer> {
        match self {
            Self::Entered(server) => Some(server),
            Self::Public(_) => None,
        }
    }
}

pub(super) struct Allowed {
    pub(super) reached: Reached,
    pub(super) seen: Option<i64>,
}

pub(super) struct Right<'a> {
    pub(super) capabilities: &'a Host,
    pub(super) invocation: &'a Invocation,
    pub(super) allowed: &'a Allowed,
}

impl Right<'_> {
    async fn holds(&self) -> Result<bool, CapabilityError> {
        let server = match &self.allowed.reached {
            Reached::Entered(server) => server,
            Reached::Public(host) => {
                let rights = self.capabilities.rights();
                return match rights.require_host(self.invocation, host).await {
                    Ok(()) => Ok(true),
                    Err(CapabilityError::Denied) => Ok(false),
                    Err(error) => Err(error),
                };
            }
        };
        let port = u16::try_from(server.port).unwrap_or_default();
        let found = self
            .capabilities
            .servers
            .at(self.invocation, &server.host, port)
            .await?;
        Ok(found.is_some_and(|found| found == *server))
    }

    async fn still_holds(&self, standing: &mut Standing) -> bool {
        standing.confirm(|| self.holds()).await.unwrap_or(false)
    }

    async fn withdrawn(&self) {
        let proof = self.capabilities.proof();
        let mut standing = proof.standing_since(self.allowed.seen);
        loop {
            standing.until_in_doubt().await;
            let seen = proof.revision();
            if !self.still_holds(&mut standing).await {
                return;
            }
            standing = proof.standing_since(seen);
        }
    }
}

impl Servers {
    fn kept_since(&self, proof: &Proof, revision: i64) -> MutexGuard<'_, Clients> {
        let mut clients = locked(&self.0);
        if clients.revision != Some(revision) {
            *clients = Clients {
                revision: Some(revision),
                ..Clients::default()
            };
            let kept = Arc::downgrade(&self.0);
            tokio::spawn(close_when_in_doubt(kept, proof.clone(), revision));
        }
        clients
    }

    pub(super) fn public(
        &self,
        (outbound, proof): (&Outbound, &Proof),
        seen: Option<i64>,
    ) -> Result<Client, CapabilityError> {
        let fresh = || outbound.client().map_err(|_| CapabilityError::Unavailable);
        let Some(revision) = seen else {
            return fresh();
        };
        let mut clients = self.kept_since(proof, revision);
        if let Some(client) = &clients.public {
            return Ok(client.clone());
        }
        let client = fresh()?;
        clients.public = Some(client.clone());
        Ok(client)
    }

    pub(super) fn client_of(
        &self,
        (outbound, proof): (&Outbound, &Proof),
        (server, port): (&ApprovedServer, u16),
        seen: Option<i64>,
    ) -> Result<Client, CapabilityError> {
        let fresh = || {
            outbound
                .client_of_server(server.in_network, server.ca.as_deref())
                .map_err(|_| {
                    CapabilityError::Invalid("the certificate authority is unusable".into())
                })
        };
        let Some(revision) = seen else {
            return fresh();
        };
        let key = (
            server.host.clone(),
            port,
            server.in_network,
            server.ca.clone(),
        );
        let mut clients = self.kept_since(proof, revision);
        if let Some(client) = clients.of.get(&key) {
            return Ok(client.clone());
        }
        let client = fresh()?;
        clients.of.insert(key, client.clone());
        Ok(client)
    }
}

pub(super) async fn while_allowed<T>(
    right: Right<'_>,
    work: impl Future<Output = Result<T, CapabilityError>>,
) -> Result<T, CapabilityError> {
    let done = tokio::select! {
        () = right.withdrawn() => return Err(CapabilityError::Denied),
        done = work => done,
    };
    let mut last = right.capabilities.proof().standing();
    if right.still_holds(&mut last).await {
        done
    } else {
        Err(CapabilityError::Denied)
    }
}
