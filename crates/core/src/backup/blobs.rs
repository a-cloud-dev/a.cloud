use std::io::{Read, Write};
use std::path::Path;

use futures_util::stream;
use tokio::io::AsyncReadExt;

use super::{Backups, blob_list_path, blob_path};
use crate::{Error, Result};

const CHUNK: usize = 1 << 20;
const HASH_LENGTH: usize = 64;

fn is_hash(text: &str) -> bool {
    text.len() == HASH_LENGTH && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn copy_verified(from: &Path, to: &Path, hash: &str) -> Result<u64> {
    let mut source = std::fs::File::open(from).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => {
            Error::invalid("blob", format!("{hash} is missing on disk"))
        }
        _ => Error::Io(error),
    })?;
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = to.with_extension("partial");
    let mut target = std::fs::File::create(&partial)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0_u8; CHUNK];
    let mut total = 0_u64;
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        target.write_all(&buffer[..read])?;
        total += u64::try_from(read).unwrap_or(0);
    }
    target.sync_all()?;
    if hasher.finalize().to_hex().as_str() != hash {
        std::fs::remove_file(&partial)?;
        return Err(Error::invalid("blob", format!("{hash} is corrupt on disk")));
    }
    std::fs::rename(&partial, to)?;
    Ok(total)
}

impl Backups {
    pub(super) async fn copy_blobs(&self, dir: &Path, hashes: &[String]) -> Result<u64> {
        let mut total = 0;
        for hash in hashes {
            let from = self.blobs.local(hash).await?;
            let to = blob_path(dir, hash);
            let hash = hash.clone();
            total += tokio::task::spawn_blocking(move || copy_verified(&from, &to, &hash))
                .await
                .map_err(|_| Error::WorkerStopped)??;
        }
        let mut list = hashes.join("\n");
        list.push('\n');
        tokio::fs::write(blob_list_path(dir), list).await?;
        Ok(total)
    }

    pub(super) async fn restore_blobs(&self, dir: &Path) -> Result<u64> {
        let list = tokio::fs::read_to_string(blob_list_path(dir)).await?;
        let mut restored = 0;
        for hash in list.lines().filter(|line| !line.is_empty()) {
            if !is_hash(hash) {
                return Err(Error::invalid("backup", "blobs.txt is damaged"));
            }
            let source = blob_path(dir, hash);
            let file =
                tokio::fs::File::open(&source)
                    .await
                    .map_err(|error| match error.kind() {
                        std::io::ErrorKind::NotFound => {
                            Error::invalid("backup", format!("blob {hash} is missing"))
                        }
                        _ => Error::Io(error),
                    })?;
            let chunks = stream::unfold(file, |mut file| async move {
                let mut buffer = vec![0_u8; CHUNK];
                match file.read(&mut buffer).await {
                    Ok(0) => None,
                    Ok(read) => {
                        buffer.truncate(read);
                        Some((Ok::<_, std::io::Error>(bytes::Bytes::from(buffer)), file))
                    }
                    Err(error) => Some((Err(error), file)),
                }
            });
            let stored = self.blobs.store(chunks, None, ()).await?.0;
            if stored.hash != hash {
                return Err(Error::invalid(
                    "backup",
                    format!("blob {hash} does not match its content"),
                ));
            }
            restored += 1;
        }
        Ok(restored)
    }
}
