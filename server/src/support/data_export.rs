use std::io;

use acloud_core::Cloud;
use acloud_core::profile::ExportedFile;
use bytes::Bytes;
use futures_util::Stream;
use serde_json::{Value, json};

use super::archive::Zipping;

const PIECE: usize = 64 * 1024;
const PAGE: usize = 1000;

struct Export {
    cloud: Cloud,
    person: i64,
    zipping: Zipping,
    ids: Vec<i64>,
    next: usize,
    has_file: bool,
}

pub async fn stream(
    cloud: &Cloud,
    person: i64,
    profile: &Value,
) -> io::Result<impl Stream<Item = io::Result<Bytes>> + Send + use<>> {
    let ids = cloud.profiles.exported_ids(person).await;
    let ids = ids.map_err(io::Error::other)?;
    let mut zipping = Zipping::default();
    zipping.text("profile.json")?;
    zipping.content(profile.to_string().as_bytes())?;
    zipping.text("files.json")?;
    zipping.content(b"[")?;
    let export = Export {
        cloud: cloud.clone(),
        person,
        zipping,
        ids,
        next: 0,
        has_file: false,
    };
    Ok(futures_util::stream::try_unfold(
        Some(export),
        |export| async {
            match export {
                Some(export) => export.next().await.map(Some),
                None => Ok(None),
            }
        },
    ))
}

impl Export {
    async fn next(mut self) -> io::Result<(Bytes, Option<Self>)> {
        while self.zipping.waiting() < PIECE {
            if self.next >= self.ids.len() {
                self.zipping.content(b"]")?;
                return Ok((self.zipping.finish()?, None));
            }
            let end = self.ids.len().min(self.next + PAGE);
            let page = &self.ids[self.next..end];
            let files = self.cloud.profiles.exported_files(self.person, page);
            let files = files.await.map_err(io::Error::other)?;
            self.next = end;
            for file in &files {
                self.add(file)?;
            }
        }
        Ok((self.zipping.take(), Some(self)))
    }

    fn add(&mut self, file: &ExportedFile) -> io::Result<()> {
        if std::mem::replace(&mut self.has_file, true) {
            self.zipping.content(b",")?;
        }
        let line = json!({
            "id": file.id,
            "parentId": file.parent_id,
            "name": file.name,
            "isFolder": file.is_dir,
            "size": file.size,
            "modifiedAt": file.mtime,
        });
        self.zipping.content(line.to_string().as_bytes())
    }
}
