mod zipping;

use std::collections::HashSet;
use std::io::{self, ErrorKind};

use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_files::blobs::BlobStream;
use acloud_files::{Entry, Of, Which};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};

use super::drive;

pub use zipping::Zipping;

pub const MAX_CHOSEN: usize = 5_000;
const MAX_ENTRIES: usize = 100_000;
const MAX_PATH_BYTES: usize = 8 * 1024 * 1024;
const PIECE: usize = 64 * 1024;

const LEFT_OUT: &str = "Not included.txt";

struct Member {
    id: i64,
    path: String,
    is_dir: bool,
}

#[derive(Default)]
pub struct Plan {
    members: Vec<Member>,
    left_out: Vec<String>,
    note: String,
    path_bytes: usize,
}

impl Plan {
    fn makes_room_for(&mut self, path: &str) -> Result<()> {
        self.path_bytes += path.len();
        if self.path_bytes > MAX_PATH_BYTES {
            return Err(too_much());
        }
        Ok(())
    }
}

fn too_much() -> Error {
    Error::invalid("ids", "too much to download at once")
}

pub async fn plan(cloud: &Cloud, user_id: i64, ids: &[i64]) -> Result<Plan> {
    let mut plan = Plan::default();
    let mut taken = HashSet::new();
    let mut seen = HashSet::new();
    let ids: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    let chosen = drive::entries(cloud, user_id, Which::Ids(&ids)).await?;
    if chosen.len() < ids.len() {
        return Err(Error::NotFound);
    }
    for entry in chosen {
        let top = unique(&mut taken, &entry.name);
        collect(cloud, user_id, entry, top, &mut plan).await?;
    }

    if !plan.left_out.is_empty() && plan.members.iter().all(|member| member.is_dir) {
        return Err(Error::Forbidden);
    }
    plan.note = unique(&mut taken, LEFT_OUT);

    Ok(plan)
}

fn unique(taken: &mut HashSet<String>, name: &str) -> String {
    let mut candidate = name.to_owned();
    let mut counter = 1;
    while !taken.insert(candidate.clone()) {
        counter += 1;
        candidate = format!("{name} ({counter})");
    }

    candidate
}

async fn collect(
    cloud: &Cloud,
    user_id: i64,
    root: Entry,
    path: String,
    plan: &mut Plan,
) -> Result<()> {
    plan.makes_room_for(&path)?;
    let mut pending = vec![(root, path)];
    while let Some((entry, path)) = pending.pop() {
        let is_left_out = !entry.node.is_dir && entry.node.content().is_err();
        let visited = plan.members.len() + plan.left_out.len();
        if visited >= MAX_ENTRIES {
            return Err(too_much());
        }
        if is_left_out {
            plan.left_out.push(path);
            continue;
        }
        plan.members.push(Member {
            id: entry.node.id,
            path: path.clone(),
            is_dir: entry.node.is_dir,
        });
        if entry.node.is_dir {
            for child in drive::all(cloud, user_id, Of::Folder(entry.node.id)).await? {
                let child_path = format!("{path}/{}", child.name);
                plan.makes_room_for(&child_path)?;
                pending.push((child, child_path));
            }
        }
    }

    Ok(())
}

pub fn stream(
    cloud: &Cloud,
    user_id: i64,
    plan: Plan,
) -> impl Stream<Item = io::Result<Bytes>> + Send + use<> {
    let sending = Sending {
        cloud: cloud.clone(),
        user_id,
        members: plan.members.into_iter(),
        left_out: plan.left_out,
        note: plan.note,
        zipping: Zipping::default(),
        source: None,
    };
    futures_util::stream::try_unfold(Some(sending), |sending| async {
        match sending {
            Some(sending) => sending.next().await.map(Some),
            None => Ok(None),
        }
    })
}

struct Source {
    parts: BlobStream,
    left: u64,
}

struct Sending {
    cloud: Cloud,
    user_id: i64,
    members: std::vec::IntoIter<Member>,
    left_out: Vec<String>,
    note: String,
    zipping: Zipping,
    source: Option<Source>,
}

impl Sending {
    async fn next(mut self) -> io::Result<(Bytes, Option<Self>)> {
        while self.zipping.waiting() < PIECE {
            if let Some(source) = &mut self.source {
                match source.parts.next().await {
                    Some(part) => self.zipping.content(&source.checked(part?)?)?,
                    None if source.left > 0 => return Err(ErrorKind::UnexpectedEof.into()),
                    None => self.source = None,
                }
            } else if let Some(member) = self.members.next() {
                self.begin(member).await?;
            } else {
                return Ok((self.finish()?, None));
            }
        }
        Ok((self.zipping.take(), Some(self)))
    }

    async fn begin(&mut self, member: Member) -> io::Result<()> {
        let entry = match drive::entry(&self.cloud, self.user_id, member.id).await {
            Err(Error::NotFound | Error::Forbidden) => {
                self.left_out.push(member.path);
                return Ok(());
            }
            found => found.map_err(io::Error::other)?,
        };
        if member.is_dir {
            return self.zipping.folder(&member.path);
        }
        let Ok(blob) = entry.node.content() else {
            self.left_out.push(member.path);
            return Ok(());
        };
        let left = u64::try_from(entry.node.size).unwrap_or(0);
        let blobs = &self.cloud.blobs;
        let parts = blobs.read(blob, 0..left).await.map_err(io::Error::other)?;
        self.source = Some(Source { parts, left });
        self.zipping.file(&member.path, left)
    }

    fn finish(mut self) -> io::Result<Bytes> {
        if !self.left_out.is_empty() {
            let paths = self.left_out.join("\n");
            let text = format!("You may not read these files:\n{paths}\n");
            self.zipping.file(&self.note, text.len() as u64)?;
            self.zipping.content(text.as_bytes())?;
        }
        self.zipping.finish()
    }
}

impl Source {
    fn checked(&mut self, part: Bytes) -> io::Result<Bytes> {
        self.left = self
            .left
            .checked_sub(part.len() as u64)
            .ok_or(ErrorKind::InvalidData)?;
        Ok(part)
    }
}
