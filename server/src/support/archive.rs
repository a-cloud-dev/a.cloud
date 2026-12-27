mod zipping;

use std::io::{self, ErrorKind};

use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_files::archive::{self, Member, Plan};
use acloud_files::blobs::{BlobStream, ReadShare};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};

use super::drive;

pub use zipping::Zipping;

const PIECE: usize = 64 * 1024;

pub async fn plan(cloud: &Cloud, user_id: i64, ids: &[i64]) -> Result<Plan> {
    let mut c = cloud.base.connection().await?;
    archive::plan(&mut c, &drive::person(cloud, user_id), ids).await
}

pub fn stream(
    cloud: &Cloud,
    user_id: i64,
    share: ReadShare,
    plan: Plan,
) -> impl Stream<Item = io::Result<Bytes>> + Send + use<> {
    let sending = Sending {
        cloud: cloud.clone(),
        user_id,
        share,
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
    share: ReadShare,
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
        let parts = blobs.read_for(self.share.clone(), blob, 0..left).await;
        let parts = parts.map_err(io::Error::other)?;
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
