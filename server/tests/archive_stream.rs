use std::time::{Duration, Instant};

use acloud_s3::testing::{Bucket, Flaw};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::client::Request;
use crate::running::{HOST, Running};
use crate::s3_copies::put;
use crate::s3_memory::{
    LARGE, MOST_EXTRA_KB, PART, SMALL, read_all, resident_kb, started_with, upload,
};

const END_OF_ARCHIVE: &[u8] = b"PK\x05\x06";
const END_OF_BODY: &[u8] = b"0\r\n\r\n";
const FILE: usize = 4 * 1024 * 1024;
const AT_ONCE: Duration = Duration::from_secs(20);

async fn ask(server: &Running, ids: &str) -> anyhow::Result<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).await?;
    let cookies: Vec<String> = server
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let head = format!(
        "GET /files/archive?ids={ids} HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\nCookie: {}\r\n\r\n",
        cookies.join("; ")
    );
    stream.write_all(head.as_bytes()).await?;
    Ok(stream)
}

fn has(bytes: &[u8], mark: &[u8]) -> bool {
    bytes.windows(mark.len()).any(|window| window == mark)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_archive_needs_no_temporary_folder() -> anyhow::Result<()> {
    let bucket = Bucket::new(1, Flaw::Nothing);
    let nowhere = [("TMPDIR", "/nowhere/at/all".to_owned())];
    let (server, login) = started_with(&bucket, &nowhere).await?;
    let first = put(&server, &login, "one.txt", b"first words".to_vec()).await?;
    let second = put(&server, &login, "two.txt", b"second words".to_vec()).await?;

    let request = Request::get(&format!("/files/archive?ids={first},{second}"));
    let reply = server.exchange(request).await?;

    assert_eq!(reply.status, 200);
    assert!(reply.body.contains("first words") && reply.body.contains("second words"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_source_that_breaks_off_does_not_look_like_a_whole_archive() -> anyhow::Result<()> {
    let bucket = Bucket::new(1, Flaw::ReadsBreak);
    let (server, login) = started_with(&bucket, &[]).await?;
    let id = put(&server, &login, "one.bin", vec![b'x'; FILE]).await?;

    let mut answer = Vec::new();
    let ended = ask(&server, &id.to_string())
        .await?
        .read_to_end(&mut answer)
        .await;

    assert!(answer.starts_with(b"HTTP/1.1 200"));
    assert!(has(&answer, b"one.bin"));
    assert!(!has(&answer, END_OF_ARCHIVE));
    assert!(ended.is_err() || !answer.ends_with(END_OF_BODY));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_stops_when_the_person_leaves() -> anyhow::Result<()> {
    let bucket = Bucket::new(1, Flaw::TricklingReads);
    let (server, login) = started_with(&bucket, &[]).await?;
    let id = put(&server, &login, "one.bin", vec![b'x'; 4 * FILE]).await?;
    let stream = ask(&server, &id.to_string()).await?;
    let started = Instant::now();
    while bucket.open_reads() == 0 {
        anyhow::ensure!(started.elapsed() < Duration::from_secs(20), "never read");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    drop(stream);
    let left = Instant::now();
    while bucket.open_reads() > 0 && left.elapsed() < AT_ONCE {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    assert_eq!(bucket.open_reads(), 0);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_archive_is_not_held_in_memory() -> anyhow::Result<()> {
    let bucket = Bucket::new(PART, Flaw::Nothing);
    let (server, login) = started_with(&bucket, &[]).await?;
    let small = put(&server, &login, "small.bin", vec![b'x'; SMALL]).await?;
    read_all(&server, ask(&server, &small.to_string()).await?).await?;
    upload(&server, &login, LARGE).await?;
    let calm = resident_kb(&server)?;

    let ids = format!("{small},{}", small + 1);
    let (head, total, peak) = read_all(&server, ask(&server, &ids).await?).await?;

    assert_eq!(head, "HTTP/1.1 200");
    assert!(total > LARGE + SMALL);
    let extra = peak.saturating_sub(calm);
    assert!(extra < MOST_EXTRA_KB, "{calm} KB calm, {extra} KB more");
    Ok(())
}
