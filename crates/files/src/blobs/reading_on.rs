use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bytes::Bytes;
use futures_util::StreamExt;

use super::pieces::Piece;
use super::{BlobStream, Blobs};

const TRIES_WITHOUT_A_BYTE: u32 = 3;

pub(super) struct Checked {
    blobs: Blobs,
    piece: Piece,
    open: Option<BlobStream>,
    taken: u64,
    failures: u32,
    blake: blake3::Hasher,
    is_unreadable: Arc<AtomicBool>,
}

impl Checked {
    pub(super) fn new(blobs: Blobs, piece: Piece, is_unreadable: Arc<AtomicBool>) -> Self {
        Self {
            blobs,
            piece,
            open: None,
            taken: 0,
            failures: 0,
            blake: blake3::Hasher::new(),
            is_unreadable,
        }
    }

    pub(super) fn stream(self) -> BlobStream {
        futures_util::stream::try_unfold(self, |mut reading| async move {
            let bytes = reading.next().await.inspect_err(|error| {
                tracing::error!(%error, "a piece of an upload cannot be read");
                reading.is_unreadable.store(true, Ordering::Release);
            })?;
            Ok(bytes.map(|bytes| (bytes, reading)))
        })
        .boxed()
    }

    async fn next(&mut self) -> io::Result<Option<Bytes>> {
        while self.taken < self.piece.size.unsigned_abs() {
            match self.read().await {
                Ok(bytes) => {
                    self.failures = 0;
                    self.taken += bytes.len() as u64;
                    self.blake.update(&bytes);
                    return Ok(Some(bytes));
                }
                Err(error) => {
                    self.open = None;
                    self.failures += 1;
                    if self.failures >= TRIES_WITHOUT_A_BYTE {
                        return Err(error);
                    }
                    tracing::info!(%error, "a piece is read on where the connection ended");
                }
            }
        }
        if self.blake.finalize().to_hex().as_str() == self.piece.hash {
            return Ok(None);
        }
        Err(io::Error::other("a piece holds other bytes than arrived"))
    }

    async fn read(&mut self) -> io::Result<Bytes> {
        let open = match &mut self.open {
            Some(open) => open,
            none => {
                let range = self.taken..self.piece.size.unsigned_abs();
                let opened = self.blobs.piece(&self.piece, range).await;
                none.insert(opened.map_err(io::Error::other)?)
            }
        };
        match open.next().await {
            Some(read) => read,
            None => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }
}
