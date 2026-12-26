use std::pin::{Pin, pin};

use acloud_base::{Error, Result};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};

use super::{Blobs, Name, Remote, Staged, StreamError, Tap};
use crate::pipeline::write_file;

const PARTS_OF_ONE_SIZE: u32 = 2_500;

pub(super) enum Place {
    File(Staged),
    Piece,
}

pub(super) struct Arrived<T> {
    pub hash: String,
    pub size: i64,
    pub tap: T,
    pub place: Place,
}

struct Whole<T> {
    blake: blake3::Hasher,
    tap: T,
}

impl<T: Tap> Tap for Whole<T> {
    fn update(&mut self, bytes: &[u8]) {
        self.blake.update(bytes);
        self.tap.update(bytes);
    }
}

struct Incoming<'a, S> {
    body: Pin<&'a mut S>,
    next: Option<std::result::Result<Bytes, StreamError>>,
    is_over: bool,
}

impl<S, E> Incoming<'_, S>
where
    S: Stream<Item = std::result::Result<Bytes, E>> + Send,
    E: Into<StreamError>,
{
    async fn has_more(&mut self) -> bool {
        while self.next.is_none() && !self.is_over {
            match self.body.next().await {
                None => self.is_over = true,
                Some(Ok(bytes)) if bytes.is_empty() => {}
                Some(item) => self.next = Some(item.map_err(Into::into)),
            }
        }
        self.next.is_some()
    }

    async fn next_within(&mut self, room: u64) -> Option<std::result::Result<Bytes, StreamError>> {
        if room == 0 || !self.has_more().await {
            return None;
        }
        let mut item = self.next.take()?;
        if let Ok(bytes) = &mut item {
            let fits = usize::try_from(room).map_or(bytes.len(), |room| room.min(bytes.len()));
            let rest = bytes.split_off(fits);
            self.next = (!rest.is_empty()).then_some(Ok(rest));
        }
        Some(item)
    }

    fn part(
        &mut self,
        room: u64,
    ) -> impl Stream<Item = std::result::Result<Bytes, StreamError>> + Send {
        futures_util::stream::unfold((self, room), |(incoming, room)| async move {
            let item = incoming.next_within(room).await?;
            let taken = item.as_ref().map_or(0, |bytes| bytes.len() as u64);
            Some((item, (incoming, room - taken)))
        })
    }
}

impl Blobs {
    pub(super) async fn arrive<S, E, T>(
        &self,
        (remote, piece): (&Remote, &str),
        body: S,
        limit: Option<i64>,
        tap: T,
    ) -> Result<Arrived<T>>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
        T: Tap,
    {
        let mut incoming = Incoming {
            body: pin!(body),
            next: None,
            is_over: false,
        };
        let mut whole = Whole {
            blake: blake3::Hasher::new(),
            tap,
        };
        let (mut size, mut number, mut parts) = (0, 0, None);
        let place = loop {
            let room = remote.part_bytes << (number / PARTS_OF_ONE_SIZE).min(3);
            let staged = self.stage();
            let left = limit.map(|limit| limit - size);
            let part = incoming.part(room);
            let (written, back) =
                write_file(staged.path.clone(), part, left, false, Some(whole)).await?;
            whole = back.ok_or(Error::WorkerStopped)?;
            size += written.size;
            let is_last = !incoming.has_more().await;
            let begun = match parts.take() {
                Some(parts) => parts,
                None if is_last => break Place::File(staged),
                None => {
                    self.claim(Name::Piece(piece)).await?;
                    remote.store.begin(Name::Piece(piece)).await?
                }
            };
            let parts = parts.insert(begun);
            parts.send(&staged.path).await?;
            if is_last {
                parts.finish().await?;
                break Place::Piece;
            }
            number += 1;
        };
        Ok(Arrived {
            hash: whole.blake.finalize().to_hex().to_string(),
            size,
            tap: whole.tap,
            place,
        })
    }
}
