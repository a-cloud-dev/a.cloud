use std::io;

use acloud_core::Cloud;
use acloud_core::profile::ExportedFile;
use bytes::Bytes;
use futures_util::Stream;
use serde_json::{Value, json};

use super::archive::Zipping;

const PIECE: usize = 64 * 1024;

struct Export {
    cloud: Cloud,
    person: i64,
    zipping: Zipping,
    last: Option<i64>,
}

pub fn stream(
    cloud: &Cloud,
    person: i64,
    profile: &Value,
) -> io::Result<impl Stream<Item = io::Result<Bytes>> + Send + use<>> {
    let mut zipping = Zipping::default();
    zipping.text("profile.json")?;
    zipping.content(profile.to_string().as_bytes())?;
    zipping.text("files.json")?;
    zipping.content(b"[")?;
    let export = Export {
        cloud: cloud.clone(),
        person,
        zipping,
        last: None,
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
            let files = self.cloud.profiles.exported_files(self.person, self.last);
            let files = files.await.map_err(io::Error::other)?;
            if files.is_empty() {
                self.zipping.content(b"]")?;
                return Ok((self.zipping.finish()?, None));
            }
            for file in &files {
                self.add(file)?;
            }
        }
        Ok((self.zipping.take(), Some(self)))
    }

    fn add(&mut self, file: &ExportedFile) -> io::Result<()> {
        if self.last.replace(file.id).is_some() {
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
