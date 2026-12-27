use std::collections::VecDeque;
use std::ops::Range;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bytes::Bytes;
use futures_util::StreamExt;
use tokio::sync::Notify;

use super::share::{Held, Permits, ReadShare, permits};
use super::{CHUNK_BYTES, UNIT_BYTES};
use crate::blobs::BlobStream;

const CHUNKS_AHEAD: usize = 2;
const FIRST_CHUNK_BYTES: usize = UNIT_BYTES;
const STALL_RELEASE: Duration = Duration::from_secs(3);
const SPARE_BUFFERS: usize = 32;
const KEPT_WHOLE: &str = "this answer is kept whole: its unread parts fill all the read buffers one \
    reader gets, so no more can be read. Let each part go before the next is asked for";

static SPARE: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

struct Block {
    buffer: Vec<u8>,
    filled: usize,
    _permits: Permits,
}

impl AsRef<[u8]> for Block {
    fn as_ref(&self) -> &[u8] {
        &self.buffer[..self.filled]
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        if self.buffer.len() != CHUNK_BYTES {
            return;
        }
        let mut spare = SPARE.lock().unwrap_or_else(PoisonError::into_inner);
        if spare.len() < SPARE_BUFFERS {
            spare.push(std::mem::take(&mut self.buffer));
        }
    }
}

fn take_buffer(wanted: usize) -> Vec<u8> {
    if wanted == CHUNK_BYTES
        && let Some(buffer) = SPARE.lock().unwrap_or_else(PoisonError::into_inner).pop()
    {
        return buffer;
    }

    vec![0_u8; wanted]
}

struct Chunk {
    bytes: Bytes,
    offset: u64,
}

#[derive(Default)]
struct Queue {
    chunks: VecDeque<Chunk>,
    last_taken: Option<Instant>,
    is_finished: bool,
    failure: Option<std::io::Error>,
}

struct Link {
    queue: Mutex<Queue>,
    producer: Notify,
    consumer: Notify,
    is_closed: AtomicBool,
}

impl Link {
    fn queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Source {
    file: Arc<std::fs::File>,
    start: u64,
    end: u64,
    share: Option<ReadShare>,
}

struct Reader {
    link: Arc<Link>,
    source: Option<Source>,
}

impl Reader {
    fn launch(&mut self) {
        if let Some(source) = self.source.take() {
            tokio::spawn(produce(source, Arc::clone(&self.link)));
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.link.is_closed.store(true, Ordering::Release);
        self.link.producer.notify_one();
    }
}

pub(crate) fn read_range(
    file: std::fs::File,
    range: Range<u64>,
    share: Option<ReadShare>,
) -> BlobStream {
    let reader = Reader {
        link: Arc::new(Link {
            queue: Mutex::new(Queue::default()),
            producer: Notify::new(),
            consumer: Notify::new(),
            is_closed: AtomicBool::new(false),
        }),
        source: Some(Source {
            file: Arc::new(file),
            start: range.start,
            end: range.end,
            share,
        }),
    };

    Box::pin(
        futures_util::stream::unfold(reader, |mut reader| async move {
            reader.launch();
            next_chunk(&reader.link).await.map(|item| (item, reader))
        })
        .fuse(),
    )
}

async fn next_chunk(link: &Link) -> Option<std::io::Result<Bytes>> {
    loop {
        let notified = link.consumer.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        {
            let mut queue = link.queue();
            if let Some(chunk) = queue.chunks.pop_front() {
                queue.last_taken = Some(Instant::now());
                link.producer.notify_one();
                return Some(Ok(chunk.bytes));
            }
            if let Some(error) = queue.failure.take() {
                return Some(Err(error));
            }
            if queue.is_finished {
                return None;
            }
        }
        link.producer.notify_one();
        notified.await;
    }
}

enum Turn {
    Read(Permits),
    Stop,
}

async fn produce(source: Source, link: Arc<Link>) {
    let Source {
        file,
        start,
        end,
        share,
    } = source;
    let mut offset = start;
    let mut size = FIRST_CHUNK_BYTES;
    let held = Held::default();
    while offset < end {
        let now = share.as_ref().map_or(size, |share| share.fitting(size));
        if share.is_some() && !held.leaves_room(now) {
            link.queue().failure = Some(std::io::Error::other(KEPT_WHOLE));
            break;
        }
        let permits = match await_turn(&link, &mut offset, now, share.as_ref()).await {
            Turn::Read(permits) => permits.counted_in(&held, now),
            Turn::Stop => return,
        };
        let wanted = usize::try_from(end - offset).map_or(now, |left| left.min(now));
        let (source, at) = (Arc::clone(&file), offset);
        let buffer = take_buffer(wanted);
        let read =
            tokio::task::spawn_blocking(move || read_block(&source, at, buffer, wanted, permits))
                .await;
        let mut queue = link.queue();
        match read {
            Ok(Ok(block)) if block.filled > 0 => {
                offset += block.filled as u64;
                queue.chunks.push_back(Chunk {
                    bytes: Bytes::from_owner(block),
                    offset: at,
                });
            }
            Ok(Err(error)) => {
                queue.failure = Some(error);
                break;
            }
            _ => break,
        }
        drop(queue);
        size = (size * 2).min(CHUNK_BYTES);
        link.consumer.notify_one();
    }
    link.queue().is_finished = true;
    link.consumer.notify_one();
}

async fn await_turn(link: &Link, offset: &mut u64, size: usize, share: Option<&ReadShare>) -> Turn {
    loop {
        if link.is_closed.load(Ordering::Acquire) {
            return Turn::Stop;
        }
        let is_full = link.queue().chunks.len() >= CHUNKS_AHEAD;
        if is_full {
            if tokio::time::timeout(STALL_RELEASE, link.producer.notified())
                .await
                .is_err()
            {
                release_if_stalled(link, offset);
            }
            continue;
        }
        match tokio::time::timeout(STALL_RELEASE, permits(share, size)).await {
            Ok(Some(permits)) => return Turn::Read(permits),
            Ok(None) => return Turn::Stop,
            Err(_) => release_if_stalled(link, offset),
        }
    }
}

fn release_if_stalled(link: &Link, offset: &mut u64) {
    let mut queue = link.queue();
    let is_stalled = queue
        .last_taken
        .is_none_or(|taken| taken.elapsed() >= STALL_RELEASE);
    if !is_stalled {
        return;
    }
    if let Some(first) = queue.chunks.front() {
        *offset = first.offset;
        queue.chunks.clear();
    }
}

fn read_block(
    file: &std::fs::File,
    offset: u64,
    mut buffer: Vec<u8>,
    wanted: usize,
    permits: Permits,
) -> std::io::Result<Block> {
    let mut filled = 0;
    while filled < wanted {
        match file.read_at(&mut buffer[filled..wanted], offset + filled as u64)? {
            0 => break,
            read => filled += read,
        }
    }

    Ok(Block {
        buffer,
        filled,
        _permits: permits,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use std::time::Duration;

    use bytes::Bytes;
    use futures_util::{StreamExt, TryStreamExt};

    use super::{BlobStream, ReadShare, read_range};

    const LARGER_THAN_A_SHARE: u64 = 20 * 1024 * 1024;

    fn shared_read() -> std::io::Result<BlobStream> {
        let file = tempfile::tempfile()?;
        file.set_len(LARGER_THAN_A_SHARE)?;
        let share = Some(ReadShare::default());
        Ok(read_range(file, 0..LARGER_THAN_A_SHARE, share))
    }

    #[tokio::test]
    async fn whoever_collects_more_than_a_share_is_told_at_once() -> std::io::Result<()> {
        let collecting = shared_read()?.try_collect::<Vec<Bytes>>();

        let ended = tokio::time::timeout(Duration::from_secs(20), collecting).await;

        let refused = ended.expect("an end").expect_err("a refusal");
        assert!(refused.to_string().contains("kept whole"), "{refused}");
        Ok(())
    }

    #[tokio::test]
    async fn whoever_lets_the_parts_go_reads_more_than_a_share() -> std::io::Result<()> {
        let mut stream = shared_read()?;
        let mut read = 0;
        while let Some(part) = stream.try_next().await? {
            read += part.len() as u64;
        }

        assert_eq!(read, LARGER_THAN_A_SHARE);
        Ok(())
    }

    #[tokio::test]
    async fn polling_past_eof_returns_none_without_panicking() {
        let mut temp = tempfile::NamedTempFile::new().expect("temp file");
        temp.write_all(b"hello world").expect("write");
        let file = temp.reopen().expect("reopen");
        let mut stream = read_range(file, 0..11, None);
        let mut collected = Vec::new();
        while let Some(chunk) = stream.next().await {
            collected.extend_from_slice(&chunk.expect("chunk"));
        }
        assert_eq!(collected, b"hello world");
        assert!(stream.next().await.is_none());
        assert!(stream.next().await.is_none());
    }
}
