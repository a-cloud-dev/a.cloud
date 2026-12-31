use std::path::{Path, PathBuf};
use std::time::Duration;

use acloud_core::Cloud;
use acloud_files::uploads::{Space, Upload};
use acloud_s3::testing::{Bucket, Flaw};
use anyhow::Context;
use tokio::net::TcpStream;

use crate::client::Request;
use crate::s3_copies::{PART, Shelf};
use crate::s3_memory::{open, started_with};
use crate::s3_parts::{HOLIDAY, cloud, cloud_with, of, patterned, store};

const PATIENCE: Duration = Duration::from_millis(500);
const LONG: Duration = Duration::from_secs(20);

async fn staged(folder: &Path, parts: usize) -> anyhow::Result<()> {
    let reached = async {
        while std::fs::read_dir(folder).map_or(0, Iterator::count) < parts {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let waited = tokio::time::timeout(LONG, reached).await;
    waited.context("the parts never reached the disk")
}

#[tokio::test]
async fn parts_on_the_disk_wait_for_each_other_and_nobody_is_refused() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::RestingReadsClose).await?;
    let cloud = cloud(&shelf, PART).await?;
    let staging = shelf.data.path().join("staging");
    let (first, second) = (patterned(130_000), patterned(110_000));
    let both = async { tokio::join!(store(&cloud.blobs, &first), store(&cloud.blobs, &second)) };
    tokio::pin!(both);

    let mut most = 0;
    let (one, two) = loop {
        tokio::select! {
            stored = &mut both => break stored,
            () = tokio::time::sleep(Duration::from_millis(10)) => {
                most = most.max(std::fs::read_dir(&staging)?.count());
            }
        }
    };

    assert_eq!((one?.size, two?.size), (130_000, 110_000));
    assert_eq!(most, 1);
    Ok(())
}

#[tokio::test]
async fn a_small_file_does_not_wait_for_a_slow_large_one() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud(&shelf, PART).await?;
    let halted =
        futures_util::StreamExt::chain(of(&patterned(20_000)), futures_util::stream::pending());
    let slow = cloud.blobs.store(halted, None, ());
    tokio::pin!(slow);
    let staging = shelf.data.path().join("staging");
    tokio::select! {
        _ = &mut slow => anyhow::bail!("a halted upload ended"),
        reached = staged(&staging, 1) => reached?,
    }

    let small = patterned(700);
    let stored = tokio::time::timeout(Duration::from_secs(20), store(&cloud.blobs, &small));

    assert_eq!(stored.await??.size, 700);
    let large = patterned(20_000);
    let waits = tokio::time::timeout(PATIENCE, store(&cloud.blobs, &large));
    assert!(waits.await.is_err());
    Ok(())
}

async fn halted(cloud: &Cloud, upload: Upload<'_>, chunk: &str) -> anyhow::Result<()> {
    let body =
        futures_util::StreamExt::chain(of(&patterned(20_000)), futures_util::stream::pending());
    cloud
        .uploads
        .put_chunk(upload, chunk, body, Space::default())
        .await?;
    Ok(())
}

#[tokio::test]
async fn a_person_with_many_slow_uploads_does_not_stop_another() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud_with(&shelf, PART, 8).await?;
    let other = Upload {
        person: 2,
        ..HOLIDAY
    };
    cloud.uploads.begin(HOLIDAY).await?;
    cloud.uploads.begin(other).await?;
    let chunks: Vec<String> = (0..12).map(|chunk| chunk.to_string()).collect();
    let slow = chunks.iter().map(|chunk| halted(&cloud, HOLIDAY, chunk));
    let slow = futures_util::future::join_all(slow);
    tokio::pin!(slow);
    let staging = shelf.data.path().join("staging");
    tokio::select! {
        _ = &mut slow => anyhow::bail!("a halted upload ended"),
        reached = staged(&staging, 2) => reached?,
    }
    let content = patterned(130_000);
    let sent = cloud
        .uploads
        .put_chunk(other, "1", of(&content), Space::default());
    tokio::select! {
        _ = &mut slow => anyhow::bail!("a halted upload ended"),
        sent = tokio::time::timeout(LONG, sent) => sent??,
    }
    let joined = tokio::time::timeout(LONG, cloud.uploads.assemble(other, None, None)).await??;
    assert_eq!(joined.size, 130_000);
    assert_eq!(std::fs::read_dir(&staging)?.count(), 2);
    Ok(())
}

fn staging_of(server: &crate::running::Running) -> anyhow::Result<PathBuf> {
    let mut settings = server.environment.iter();
    let data = settings.find(|(name, _)| *name == "DATA_DIR");
    let (_, data) = data.context("no data directory")?;
    Ok(Path::new(data).join("staging"))
}

async fn stalled(address: &crate::running::Running, login: &str) -> anyhow::Result<TcpStream> {
    use tokio::io::AsyncWriteExt;

    let line = "PUT /remote.php/dav/files/root/stalled.bin";
    let mut stream = open(address, line, login, 3_000_000).await?;
    stream.write_all(&vec![b'x'; 2_000_000]).await?;
    Ok(stream)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_falls_silent_gives_its_place_back() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::Nothing);
    let settings = [
        ("SERVER_IDLE_TIMEOUT", "3".to_owned()),
        ("S3_PARTS_AT_ONCE", "1".to_owned()),
    ];
    let (server, login) = started_with(&bucket, &settings).await?;
    let mut silent = stalled(&server, &login).await?;
    staged(&staging_of(&server)?, 1).await?;

    let mut put = Request::new("PUT", "/remote.php/dav/files/root/other.bin");
    put.body = patterned(2_000_000);
    let started = std::time::Instant::now();
    let sent = server.exchange(put.header("authorization", &login));
    let reply = tokio::time::timeout(LONG, sent)
        .await
        .context("the place was never given back")??;

    assert_eq!(reply.status, 201);
    assert!(started.elapsed() > Duration::from_secs(1));
    let mut answer = String::new();
    let read = tokio::io::AsyncReadExt::read_to_string(&mut silent, &mut answer);
    tokio::time::timeout(LONG, read).await??;
    assert!(answer.starts_with("HTTP/1.1 408"), "{answer}");
    Ok(())
}
