use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, LazyLock, Weak};
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::files::{DesignCheckpoint, Entry, Session};
use acloud_core::iam::catalogue::{OFFICE_EDIT, OFFICE_VIEW};
use acloud_core::iam::{Kind, Resource};
use bytes::Bytes;
use futures_util::StreamExt;
use serde_json::json;
use sqlx::PgConnection;
use tokio::sync::{Mutex, mpsc};

mod worker;
pub use worker::{FILE_LIMIT, FRAME_LIMIT};
use worker::{Reply, Worker};

pub const CAPABILITY: &str = "acloud-design-engine-live-v1";
pub const MAX_PEERS: usize = 12;
const MAX_ROOMS: usize = 12;
const ADVISORY_NAMESPACE: i64 = 0x4649_4743_5241_4654;
const DB_DEADLINE: Duration = Duration::from_secs(6);

type Fail = Box<dyn std::error::Error + Send + Sync>;
type LiveResult<T> = Result<T, Fail>;
pub type Shared = Arc<Mutex<Option<Room>>>;
static ROOMS: LazyLock<Mutex<BTreeMap<i64, Weak<Mutex<Option<Room>>>>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

struct Peer {
    sender: mpsc::Sender<Bytes>,
}

pub struct Room {
    file_id: i64,
    etag: String,
    _lease: PgConnection,
    authority: Worker,
    peers: BTreeMap<u32, Peer>,
    fenced: bool,
}

pub async fn acquire(file_id: i64) -> Option<Shared> {
    let mut rooms = ROOMS.lock().await;
    rooms.retain(|_, room| room.strong_count() > 0);
    if let Some(room) = rooms.get(&file_id).and_then(Weak::upgrade) {
        return Some(room);
    }
    if rooms.len() >= MAX_ROOMS {
        return None;
    }
    let room = Arc::new(Mutex::new(None));
    rooms.insert(file_id, Arc::downgrade(&room));
    Some(room)
}

pub async fn current_access(
    cloud: &Cloud,
    user_id: i64,
    file_id: i64,
) -> LiveResult<(Entry, bool)> {
    let entry = cloud.files.find(user_id, file_id).await?;
    if entry.node.is_dir
        || entry.node.trashed_at.is_some()
        || !entry.node.name.to_ascii_lowercase().ends_with(".figcraft")
        || entry.node.size < 1
        || entry.node.size > FILE_LIMIT as i64
    {
        return Err("unsupported Design file".into());
    }
    let node = Resource {
        kind: Kind::Node,
        id: file_id,
    };
    cloud.iam.require(user_id, OFFICE_VIEW, node).await?;
    let edit = cloud.iam.decide(user_id, OFFICE_EDIT, node).await?.allowed
        && !cloud.files.is_locked_for(user_id, file_id).await?;
    Ok((entry, edit))
}

async fn seed(cloud: &Cloud, user: i64, entry: &Entry) -> LiveResult<(Vec<u8>, Vec<u8>)> {
    let node = &entry.node;
    let pointer = node.blob.as_deref().ok_or("missing native Design file")?;
    let mut stream = cloud
        .files
        .blobs()
        .read(pointer, 0, u64::try_from(node.size)?)
        .await?;
    let mut data = Vec::with_capacity(usize::try_from(node.size)?);
    while let Some(part) = stream.next().await {
        let bytes = part?;
        if data.len().saturating_add(bytes.len()) > FILE_LIMIT {
            return Err("native Design file exceeds budget".into());
        }
        data.extend_from_slice(&bytes);
    }
    if !data.starts_with(b"PK\x03\x04") {
        return Err("invalid native Design file".into());
    }
    let state = cloud
        .files
        .design_checkpoint(user, node.id, &node.etag)
        .await?
        .map(|checkpoint| checkpoint.authority_state)
        .unwrap_or_default();
    Ok((data, state))
}

impl Room {
    pub async fn open(cloud: &Cloud, worker: &Path, user: i64, entry: &Entry) -> LiveResult<Self> {
        let mut lease = tokio::time::timeout(DB_DEADLINE, cloud.db.acquire())
            .await??
            .detach();
        let held: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
            .bind(entry.node.id ^ ADVISORY_NAMESPACE)
            .fetch_one(&mut lease)
            .await?;
        if !held {
            return Err("Design room is already active on another server".into());
        }
        let (native, state) = tokio::time::timeout(DB_DEADLINE, seed(cloud, user, entry)).await??;
        let mut authority = Worker::spawn(worker)?;
        let (reply, frames) = authority
            .exchange(json!({"op":"init"}), &[&native, &state])
            .await?;
        if reply.status != "ready" || !frames.is_empty() {
            return Err("Design authority did not initialize".into());
        }
        Ok(Self {
            file_id: entry.node.id,
            etag: entry.node.etag.clone(),
            _lease: lease,
            authority,
            peers: BTreeMap::new(),
            fenced: false,
        })
    }

    pub fn current(&self, entry: &Entry) -> bool {
        !self.fenced && self.etag == entry.node.etag
    }

    pub fn fence(&mut self) {
        self.fenced = true;
        self.peers.clear();
        self.authority.stop();
    }

    pub async fn join(
        &mut self,
        name: &str,
        can_edit: bool,
        hello: &[u8],
        sender: mpsc::Sender<Bytes>,
    ) -> LiveResult<Option<u32>> {
        if self.fenced || self.peers.len() >= MAX_PEERS {
            return Ok(None);
        }
        let role = if can_edit { "edit" } else { "view" };
        let name: String = name.chars().take(64).collect();
        let (reply, frames) = self
            .authority
            .exchange(json!({"op":"join","role":role,"name":name}), &[hello])
            .await?;
        if reply.status == "error" && reply.code.as_deref() == Some("join_refused") {
            return Ok(None);
        }
        let peer = reply
            .peer
            .filter(|id| !self.peers.contains_key(id))
            .ok_or("Design authority refused join")?;
        self.peers.insert(peer, Peer { sender });
        self.deliver(reply, frames).await?;
        Ok(Some(peer))
    }

    pub async fn receive(
        &mut self,
        cloud: &Cloud,
        peer: u32,
        user: i64,
        data: &[u8],
    ) -> LiveResult<bool> {
        if self.fenced || !self.peers.contains_key(&peer) {
            return Ok(false);
        }
        let (reply, frames) = self
            .authority
            .exchange(json!({"op":"receive","peer":peer}), &[data])
            .await?;
        if reply.status == "error" && reply.code.as_deref() == Some("peer_frame_refused") {
            self.leave(peer).await?;
            return Ok(false);
        }
        if reply.status != "pending" {
            return self.deliver(reply, frames).await.map(|()| true);
        }
        self.persist(cloud, user, reply, frames).await?;
        let (reply, frames) = self.authority.exchange(json!({"op":"commit"}), &[]).await?;
        self.deliver(reply, frames).await.map(|()| true)
    }

    async fn persist(
        &mut self,
        cloud: &Cloud,
        user: i64,
        reply: Reply,
        frames: Vec<Vec<u8>>,
    ) -> LiveResult<()> {
        let [native, state, batch] =
            <[Vec<u8>; 3]>::try_from(frames).map_err(|_| "invalid Design checkpoint")?;
        if !native.starts_with(b"PK\x03\x04") || native.len() > FILE_LIMIT {
            return Err("Design checkpoint native file invalid".into());
        }
        let checkpoint = DesignCheckpoint {
            seq: reply.seq.ok_or("checkpoint has no sequence")?,
            authority_state: state,
            latest_batch: batch,
        };
        let file = self.file_id;
        let store = async {
            let quota = cloud.files.upload_limit(user, file).await?;
            let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(native))]);
            let blob = cloud.files.blobs().store(stream, quota).await?;
            cloud
                .files
                .save_design_node(
                    user,
                    file,
                    blob,
                    &self.etag,
                    Session {
                        is_checkpoint: true,
                        window_seconds: 900,
                    },
                    &checkpoint,
                )
                .await
        };
        let result = tokio::time::timeout(DB_DEADLINE, store).await??;
        self.etag = result.entry.node.etag;
        Ok(())
    }

    async fn deliver(&mut self, reply: Reply, frames: Vec<Vec<u8>>) -> LiveResult<()> {
        let mut stalled = self.dispatch(reply, frames)?;
        while let Some(peer) = stalled.pop() {
            if self.peers.remove(&peer).is_some() {
                let (reply, frames) = self
                    .authority
                    .exchange(json!({"op":"leave","peer":peer}), &[])
                    .await?;
                stalled.extend(self.dispatch(reply, frames)?);
            }
        }
        Ok(())
    }

    fn dispatch(&self, reply: Reply, frames: Vec<Vec<u8>>) -> LiveResult<Vec<u32>> {
        if reply.status != "ready" || reply.deliveries.len() != frames.len() {
            return Err("unexpected Design authority result".into());
        }
        let mut stalled = Vec::new();
        for (frame, rule) in frames.into_iter().zip(reply.deliveries) {
            let data = Bytes::from(frame);
            for (peer, target) in &self.peers {
                if !stalled.contains(peer)
                    && rule.to(*peer)
                    && target.sender.try_send(data.clone()).is_err()
                {
                    stalled.push(*peer);
                }
            }
        }
        Ok(stalled)
    }

    pub async fn leave(&mut self, peer: u32) -> LiveResult<()> {
        if self.fenced || self.peers.remove(&peer).is_none() {
            return Ok(());
        }
        let (reply, frames) = self
            .authority
            .exchange(json!({"op":"leave","peer":peer}), &[])
            .await?;
        self.deliver(reply, frames).await
    }
}
