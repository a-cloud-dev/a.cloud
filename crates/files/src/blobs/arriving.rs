use std::collections::VecDeque;
use std::path::Path;
use std::pin::{Pin, pin};
use std::sync::Arc;

use acloud_base::{Error, Result};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use tokio::sync::OwnedSemaphorePermit;

use super::{Blobs, Name, Remote, Staged, StreamError, Tap};
use crate::pipeline::write_file;

const PARTS_OF_ONE_SIZE: u32 = 2_500;
const SMALL_PART: u64 = 64;

pub(super) struct Laid {
    staged: Staged,
    _room: OwnedSemaphorePermit,
}

impl Laid {
    pub(super) fn path(&self) -> &Path {
        &self.staged.path
    }
}

pub(super) enum Place {
    File(Laid),
    Piece,
}

pub(super) struct Arrived<T> {
    pub hash: String,
    pub size: i64,
    pub tap: T,
    pub place: Place,
}

pub(super) struct Whole<T> {
    pub(super) blake: blake3::Hasher,
    pub(super) tap: T,
}

impl<T: Tap> Tap for Whole<T> {
    fn update(&mut self, bytes: &[u8]) {
        self.blake.update(bytes);
        self.tap.update(bytes);
    }
}

struct Incoming<'a, S> {
    body: Pin<&'a mut S>,
    ahead: VecDeque<std::result::Result<Bytes, StreamError>>,
    is_over: bool,
}

impl<S, E> Incoming<'_, S>
where
    S: Stream<Item = std::result::Result<Bytes, E>> + Send,
    E: Into<StreamError>,
{
    async fn pull(&mut self) -> u64 {
        let Some(item) = self.body.next().await else {
            self.is_over = true;
            return 0;
        };
        let length = item.as_ref().map_or(0, |bytes| bytes.len() as u64);
        if length > 0 || item.is_err() {
            self.ahead.push_back(item.map_err(Into::into));
        }
        length
    }

    async fn ends_within(&mut self, room: u64) -> bool {
        let mut read = 0;
        while !self.is_over && read <= room && !self.ahead.back().is_some_and(|item| item.is_err())
        {
            read += self.pull().await;
        }
        read <= room
    }

    async fn has_more(&mut self) -> bool {
        while self.ahead.is_empty() && !self.is_over {
            self.pull().await;
        }
        !self.ahead.is_empty()
    }

    async fn next_within(&mut self, room: u64) -> Option<std::result::Result<Bytes, StreamError>> {
        if room == 0 || !self.has_more().await {
            return None;
        }
        let mut item = self.ahead.pop_front()?;
        if let Ok(bytes) = &mut item {
            let fits = usize::try_from(room).map_or(bytes.len(), |room| room.min(bytes.len()));
            let rest = bytes.split_off(fits);
            if !rest.is_empty() {
                self.ahead.push_front(Ok(rest));
            }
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
    async fn lay(&self, places: u32) -> Result<Laid> {
        let room = Arc::clone(&self.laid)
            .acquire_many_owned(places)
            .await
            .map_err(|_| Error::WorkerStopped)?;
        Ok(Laid {
            staged: self.stage(),
            _room: room,
        })
    }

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
            ahead: VecDeque::new(),
            is_over: false,
        };
        let is_small = incoming.ends_within(remote.part_bytes / SMALL_PART).await;
        let mut whole = Whole {
            blake: blake3::Hasher::new(),
            tap,
        };
        let (mut size, mut number, mut parts) = (0, 0, None);
        let place = loop {
            let places = (1 << (number / PARTS_OF_ONE_SIZE).min(3)).min(remote.parts_at_once);
            let room = remote.part_bytes * u64::from(places);
            let laid = self.lay(if is_small { 0 } else { places }).await?;
            let left = limit.map(|limit| limit - size);
            let part = incoming.part(room);
            let (written, back) =
                write_file(laid.path().to_owned(), part, left, false, Some(whole)).await?;
            whole = back.ok_or(Error::WorkerStopped)?;
            size += written.size;
            let is_last = !incoming.has_more().await;
            let begun = match parts.take() {
                Some(parts) => parts,
                None if is_last => break Place::File(laid),
                None => {
                    self.claim(Name::Piece(piece)).await?;
                    remote.store.begin(Name::Piece(piece)).await?
                }
            };
            let parts = parts.insert(begun);
            parts.send(laid.path()).await?;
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
