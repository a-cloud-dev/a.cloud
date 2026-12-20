use figcraft_collab::message::{decode, encode};
use figcraft_collab::{ClientMsg, Error, Journal, Outgoing, Server};
use std::future::Future;

use super::gate::{self, Access, Frame, Refusal};

#[derive(Debug)]
pub struct DurableAppend {
    pub seq: u64,
    pub authority_state: Vec<u8>,
    pub latest_batch: Vec<u8>,
}

#[derive(Debug)]
pub enum Fault {
    Fenced,
    Protocol(Error),
    Access(Refusal),
    Store,
}

pub struct DurableAuthority {
    inner: Option<Server>,
}

impl DurableAuthority {
    pub fn from_authority(mut server: Server) -> Self {
        server.journaling(true);
        Self {
            inner: Some(server),
        }
    }

    pub async fn receive<F>(
        &mut self,
        peer: u32,
        attached: Access,
        fresh: Option<Access>,
        binary: &[u8],
        commit: impl FnOnce(DurableAppend) -> F,
    ) -> Result<Vec<Outgoing>, Fault>
    where
        F: Future<Output = bool>,
    {
        if self.inner.is_none() {
            return Err(Fault::Fenced);
        }
        let message = decode::<ClientMsg>(binary, 2 * 1024 * 1024).map_err(Fault::Protocol)?;
        let frame = match &message {
            ClientMsg::Changes { .. } => Frame::Mutation,
            ClientMsg::Presence(_) => Frame::Presence,
            ClientMsg::Ack { .. } => Frame::Ack,
            ClientMsg::Ping => Frame::Ping,
            ClientMsg::Images { .. } => Frame::Images,
            _ => Frame::Unsupported,
        };
        gate::receive(attached, fresh, frame, binary.len()).map_err(Fault::Access)?;
        let mut server = self.inner.take().ok_or(Fault::Fenced)?;
        let before = server.seq();
        let replies = server.receive(peer, message);
        let seq = server.seq();
        let journal = server.take_journal();
        if seq != before {
            if seq != before.checked_add(1).ok_or(Fault::Fenced)?
                || journal
                    .iter()
                    .filter(|j| matches!(j, Journal::Accepted(_)))
                    .count()
                    != 1
            {
                return Err(Fault::Fenced);
            }
            let append = DurableAppend {
                seq,
                authority_state: encode(&server.state().map_err(Fault::Protocol)?)
                    .map_err(Fault::Protocol)?,
                latest_batch: encode(&journal).map_err(Fault::Protocol)?,
            };
            if !commit(append).await {
                return Err(Fault::Store);
            }
        }
        self.inner = Some(server);
        Ok(replies)
    }
}
