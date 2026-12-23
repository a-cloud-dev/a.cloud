#![expect(clippy::expect_used)]

use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::client::{Reply, Request};
use crate::component_http::pages::installed;
use crate::running::{HOST, PASSWORD, Running};

const LIMIT: usize = 256 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
const SAMPLE_EVERY: usize = 256;
const MOST_EXTRA_KB: u64 = 96 * 1024;

fn resident_kb(pid: u32) -> u64 {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .expect("ps");

    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .expect("a resident size")
}

async fn send_file(server: &Running, size: usize) -> (u16, u64) {
    let mut stream = TcpStream::connect(("127.0.0.1", server.port))
        .await
        .expect("connect");
    let cookie = server
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
    let head = format!(
        "POST /apps/page-probe/uploads?name=large.bin HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nConnection: close\r\nCookie: {cookie}\r\nx-acloud-zone: admin\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await.expect("head");
    let chunk = vec![7_u8; CHUNK];
    let mut peak = 0;
    for index in 0..size.div_ceil(CHUNK) {
        let length = CHUNK.min(size - index * CHUNK);
        if stream.write_all(&chunk[..length]).await.is_err() {
            break;
        }
        if index % SAMPLE_EVERY == 0 {
            peak = peak.max(resident_kb(server.child.id()));
        }
    }
    let mut raw = Vec::new();
    let _closed_early = stream.read_to_end(&mut raw).await;
    peak = peak.max(resident_kb(server.child.id()));

    (Reply::parse(&raw).status, peak)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement; needs a package built with fixtures/page-probe/build.sh"]
async fn an_upload_of_the_largest_size_is_not_held_in_memory() {
    let path = std::env::var("ACLOUD_PAGE_PACKAGE").expect("ACLOUD_PAGE_PACKAGE");
    let package = std::fs::read(path).expect("the built package");
    let (world, _shelf) = installed(package).await;
    let mut server = Running::start_with(&world.database.environment()).await;
    let login =
        Request::post("/login").json(&json!({"login": "component-member", "password": PASSWORD}));
    assert_eq!(server.send(login).await.0, 302);
    assert_eq!(send_file(&server, CHUNK).await.0, 200);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let calm = resident_kb(server.child.id());

    let (status, peak) = send_file(&server, LIMIT).await;

    println!(
        "resident: {} MB calm, {} MB at most",
        calm / 1024,
        peak / 1024
    );
    assert_eq!(status, 200);
    assert!(peak.saturating_sub(calm) < MOST_EXTRA_KB);
    assert_eq!(send_file(&server, LIMIT + 1).await.0, 413);
}
