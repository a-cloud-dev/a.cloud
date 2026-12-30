use std::time::Duration;

use acloud_s3::testing::{self as s3_bucket, Bucket, Flaw};
use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::client::Request;
use crate::running::{HOST, PASSWORD, Running, basic};

pub const SMALL: usize = 1024 * 1024;
pub const LARGE: usize = 256 * 1024 * 1024;
pub const PART: usize = 64 * 1024 * 1024;
const BLOCK: usize = 64 * 1024;
const SAMPLE_EVERY: usize = 128;
pub const MOST_EXTRA_KB: u64 = 64 * 1024;

pub fn resident_kb(server: &Running) -> anyhow::Result<u64> {
    let status = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &server.child.id().to_string()])
        .output()?;
    Ok(String::from_utf8_lossy(&status.stdout).trim().parse()?)
}

pub async fn started_with(
    bucket: &Bucket,
    extra: &[(&'static str, String)],
) -> anyhow::Result<(Running, String)> {
    let mut settings = vec![
        ("BLOB_BACKEND", "s3".to_owned()),
        ("S3_ALLOW_HTTP", "true".to_owned()),
        ("S3_ENDPOINT", bucket.serve().await?),
        ("S3_BUCKET", s3_bucket::NAME.to_owned()),
        ("S3_REGION", s3_bucket::REGION.to_owned()),
        ("S3_ACCESS_KEY", s3_bucket::ACCESS_KEY.to_owned()),
        ("S3_SECRET_KEY", s3_bucket::SECRET_KEY.to_owned()),
    ];
    settings.extend(extra.iter().cloned());
    let mut server = Running::start_with(&settings).await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    let (_, body) = server
        .send(Request::post("/account/apps").json(&json!({"name": "memory"})))
        .await;
    let created: Value = serde_json::from_str(&body)?;
    let secret = created["secret"].as_str().context("no secret")?;
    Ok((server, basic("root", secret)))
}

pub async fn open(
    server: &Running,
    line: &str,
    login: &str,
    length: usize,
) -> anyhow::Result<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).await?;
    let head = format!(
        "{line} HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\nAuthorization: {login}\r\nContent-Length: {length}\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await?;
    Ok(stream)
}

pub async fn read_all(
    server: &Running,
    mut stream: TcpStream,
) -> anyhow::Result<(String, usize, u64)> {
    let mut block = vec![0_u8; BLOCK];
    let (mut head, mut total, mut peak) = (String::new(), 0, 0);
    let mut watch = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            _ = watch.tick() => peak = peak.max(resident_kb(server)?),
            read = stream.read(&mut block) => {
                let read = read?;
                if head.is_empty() {
                    head = String::from_utf8_lossy(&block[..read.min(12)]).into_owned();
                }
                if read == 0 {
                    return Ok((head, total, peak.max(resident_kb(server)?)));
                }
                total += read;
            }
        }
    }
}

pub async fn upload(server: &Running, login: &str, size: usize) -> anyhow::Result<u64> {
    let line = format!("PUT /remote.php/dav/files/root/{size}.bin");
    let mut stream = open(server, &line, login, size).await?;
    let block = vec![7_u8; BLOCK];
    let mut peak = 0;
    for index in 0..size / BLOCK {
        stream.write_all(&block).await?;
        if index % SAMPLE_EVERY == 0 {
            peak = peak.max(resident_kb(server)?);
        }
    }
    let (head, _, later) = read_all(server, stream).await?;
    assert_eq!(head, "HTTP/1.1 201");
    Ok(peak.max(later))
}

async fn download(server: &Running, login: &str, size: usize) -> anyhow::Result<u64> {
    let line = format!("GET /remote.php/dav/files/root/{size}.bin");
    let stream = open(server, &line, login, 0).await?;
    let (head, total, peak) = read_all(server, stream).await?;
    assert_eq!(head, "HTTP/1.1 200");
    assert!(total >= size);
    Ok(peak)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_file_goes_to_s3_and_back_without_being_held_in_memory() -> anyhow::Result<()> {
    let bucket = Bucket::new(PART, Flaw::Nothing);
    let (server, login) = started_with(&bucket, &[]).await?;
    upload(&server, &login, SMALL).await?;
    download(&server, &login, SMALL).await?;
    let calm = resident_kb(&server)?;

    let up = upload(&server, &login, LARGE).await?.saturating_sub(calm);
    let down = download(&server, &login, LARGE).await?.saturating_sub(calm);

    assert_eq!((bucket.parts(), bucket.largest_request()), (4, PART));
    let mut sizes = bucket.sizes();
    sizes.sort_unstable();
    assert_eq!(sizes, [SMALL, LARGE]);
    assert!(
        up < MOST_EXTRA_KB && down < MOST_EXTRA_KB,
        "{calm} KB calm, {up} KB more for the upload, {down} KB more for the download"
    );
    Ok(())
}
