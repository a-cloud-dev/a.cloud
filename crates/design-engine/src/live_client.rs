use std::fmt;

use figcraft_collab::message::{decode_server, encode};
use figcraft_collab::{Access, Client, ClientMsg, Document, Peer, Presence, Recompute, ServerMsg};

const MAX_SERVER_FRAME: usize = 16 * 1024 * 1024;
const MAX_CLIENT_FRAME: usize = 2 * 1024 * 1024;
const MAX_PRESENCE_FRAME: usize = 4096;
const MAX_PENDING: usize = 64;

#[derive(Debug)]
pub enum LiveError {
    Protocol(figcraft_collab::Error),
    UnexpectedFrame,
    FrameTooLarge,
    ReadOnly,
    Backlog,
    Fenced,
}

impl fmt::Display for LiveError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol(error) => error.fmt(out),
            Self::UnexpectedFrame => out.write_str("unexpected collaboration message"),
            Self::FrameTooLarge => out.write_str("collaboration frame exceeds its byte limit"),
            Self::ReadOnly => out.write_str("this collaboration session is read-only"),
            Self::Backlog => out.write_str("waiting for the collaboration server to confirm edits"),
            Self::Fenced => out.write_str("collaboration session must rejoin"),
        }
    }
}

impl std::error::Error for LiveError {}

pub type Result<T> = std::result::Result<T, LiveError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LiveStatus {
    pub seq: u64,
    pub pending: usize,
    pub read_only: bool,
    pub fenced: bool,
}

#[derive(Debug)]
pub struct LiveUpdate {
    pub outgoing: Vec<Vec<u8>>,
    pub refresh_document: bool,
    pub notices: Vec<String>,
    pub status: LiveStatus,
}

pub struct LiveClient {
    client: Client,
    fenced: bool,
}

impl LiveClient {
    pub fn hello() -> Result<Vec<u8>> {
        let ClientMsg::Hello(mut hello) = Client::hello("drive", "host-managed", "", "#536FED")
        else {
            return Err(LiveError::UnexpectedFrame);
        };
        hello.client_version = hello
            .client_version
            .split_ascii_whitespace()
            .filter(|value| {
                matches!(
                    *value,
                    "packed"
                        | "design-review"
                        | "delta-snapshot"
                        | "plugin-data"
                        | "node-guid"
                        | "repeat"
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        encode_frame(&ClientMsg::Hello(hello), MAX_CLIENT_FRAME)
    }

    pub fn welcome(bytes: &[u8]) -> Result<Self> {
        let welcome = incoming(bytes)?;
        match welcome {
            ServerMsg::Welcome { .. } => {}
            ServerMsg::Refused { reason } => {
                return Err(LiveError::Protocol(figcraft_collab::Error::Protocol(
                    reason,
                )));
            }
            _ => return Err(LiveError::UnexpectedFrame),
        }
        let client = Client::join(welcome).map_err(LiveError::Protocol)?;
        Ok(Self {
            client,
            fenced: false,
        })
    }

    #[must_use]
    pub fn peer_id(&self) -> u32 {
        self.client.id()
    }

    #[must_use]
    pub fn status(&self) -> LiveStatus {
        LiveStatus {
            seq: self.client.seq(),
            pending: self.client.pending(),
            read_only: self.fenced || self.client.access() != Access::Edit,
            fenced: self.fenced,
        }
    }

    #[must_use]
    pub fn document(&self) -> &Document {
        self.client.document()
    }

    #[must_use]
    pub fn confirmed_document(&self) -> &Document {
        self.client.confirmed().document()
    }

    pub fn peers(&self) -> impl Iterator<Item = &Peer> {
        self.client.peers()
    }

    #[must_use]
    pub fn peer_presence(&self, id: u32) -> Option<&Presence> {
        self.client.presence_of(id)
    }

    pub fn submit(&mut self, edited: &Document) -> Result<Option<Vec<u8>>> {
        self.require_edit()?;
        let outgoing = self.client.edit(edited).map_err(LiveError::Protocol)?;
        self.encode(outgoing)
    }

    pub fn presence(&self, presence: Presence) -> Result<Vec<u8>> {
        self.require_active()?;
        encode_frame(&ClientMsg::Presence(presence), MAX_PRESENCE_FRAME)
    }

    pub fn apply(&mut self, bytes: &[u8], recompute: &dyn Recompute) -> Result<LiveUpdate> {
        self.require_active()?;
        let result = self.apply_active(bytes, recompute);
        if result.is_err() {
            self.fence();
        }
        result
    }

    pub fn fence(&mut self) {
        self.fenced = true;
        self.client.disconnect();
    }

    fn require_active(&self) -> Result<()> {
        if self.fenced {
            Err(LiveError::Fenced)
        } else {
            Ok(())
        }
    }

    fn require_edit(&self) -> Result<()> {
        self.require_active()?;
        if self.client.access() != Access::Edit {
            return Err(LiveError::ReadOnly);
        }
        if self.client.pending() >= MAX_PENDING {
            return Err(LiveError::Backlog);
        }
        Ok(())
    }

    fn encode(&mut self, outgoing: Option<ClientMsg>) -> Result<Option<Vec<u8>>> {
        let result = outgoing
            .map(|message| encode_frame(&message, MAX_CLIENT_FRAME))
            .transpose();
        if result.is_err() {
            self.fence();
        }
        result
    }

    fn apply_active(&mut self, bytes: &[u8], recompute: &dyn Recompute) -> Result<LiveUpdate> {
        let message = incoming(bytes)?;
        let refresh_document = match &message {
            ServerMsg::Changes(_) | ServerMsg::Reject { .. } => true,
            ServerMsg::Presence { .. }
            | ServerMsg::PeerJoined(_)
            | ServerMsg::PeerLeft { .. }
            | ServerMsg::Pong
            | ServerMsg::Refused { .. } => false,
            _ => return Err(LiveError::UnexpectedFrame),
        };
        let before = self.client.seq();
        let mut outgoing = self
            .client
            .receive(message, recompute)
            .map_err(LiveError::Protocol)?;
        if self.client.seq() > before {
            outgoing.push(ClientMsg::Ack {
                seq: self.client.seq(),
            });
        }
        Ok(LiveUpdate {
            outgoing: outgoing
                .iter()
                .map(|message| encode_frame(message, MAX_CLIENT_FRAME))
                .collect::<Result<_>>()?,
            refresh_document,
            notices: self
                .client
                .take_notices()
                .into_iter()
                .map(|notice| notice.message())
                .collect(),
            status: self.status(),
        })
    }
}

fn encode_frame(message: &ClientMsg, limit: usize) -> Result<Vec<u8>> {
    let bytes = encode(message).map_err(LiveError::Protocol)?;
    if bytes.len() > limit {
        return Err(LiveError::FrameTooLarge);
    }
    Ok(bytes)
}

fn incoming(bytes: &[u8]) -> Result<ServerMsg> {
    if bytes.len() > MAX_SERVER_FRAME {
        return Err(LiveError::FrameTooLarge);
    }
    decode_server(bytes, MAX_SERVER_FRAME).map_err(LiveError::Protocol)
}
