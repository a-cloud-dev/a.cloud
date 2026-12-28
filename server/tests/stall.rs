#![expect(dead_code, clippy::expect_used, clippy::panic)]

#[path = "binary_http/client.rs"]
mod client;
#[cfg(test)]
mod free_ports;
#[path = "binary_http/running.rs"]
mod running;
mod support;

use std::time::{Duration, Instant};

use client::Request;
use running::{HOST, PASSWORD, Running, basic};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const STALLED_EACH: usize = if cfg!(target_os = "macos") { 20 } else { 600 };
const SOCKET_BUFFER: u32 = 8 * 1024;
const BATCH: usize = 50;

fn stalled_each() -> usize {
    std::env::var("STALLED_EACH")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(STALLED_EACH)
}
const BIG_BYTES: usize = 32 * 1024 * 1024;
const PARTIAL_BODY: usize = 2 * 1024;
const MEMORY_CAP_KB: u64 = 900 * 1024;
const QUICK: Duration = Duration::from_secs(3);
const IDLE_LIMIT: Duration = Duration::from_secs(8);
const LONG_SILENCE: Duration = Duration::from_secs(45);
const TIME_TO_DRAIN: Duration = Duration::from_secs(40);

fn resident_kb(pid: u32) -> u64 {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .expect("ps");

    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or(0)
}

async fn send_patiently(stream: &mut TcpStream, bytes: &[u8]) {
    for _ in 0..200 {
        match stream.write_all(bytes).await {
            Ok(()) => return,
            Err(error) if error.raw_os_error() == Some(55) => {
                tokio::time::sleep(Duration::from_millis(50)).await
            }
            Err(error) => panic!("write failed: {error}"),
        }
    }
    panic!("the kernel never had buffer space");
}

async fn connect_and_send(port: u16, head: String, body: Vec<u8>) -> TcpStream {
    let socket = tokio::net::TcpSocket::new_v4().expect("socket");
    socket
        .set_send_buffer_size(SOCKET_BUFFER)
        .expect("send buffer");
    socket
        .set_recv_buffer_size(SOCKET_BUFFER)
        .expect("receive buffer");
    let mut stream = socket
        .connect(([127, 0, 0, 1], port).into())
        .await
        .expect("connect");
    send_patiently(&mut stream, head.as_bytes()).await;
    if !body.is_empty() {
        send_patiently(&mut stream, &body).await;
    }

    stream
}

async fn open_stalled(port: u16, authorization: &str) -> Vec<TcpStream> {
    let mut sockets = Vec::new();
    for batch in 0..stalled_each().div_ceil(BATCH) {
        let mut opening = Vec::new();
        for index in 0..BATCH {
            let number = batch * BATCH + index;
            let download = format!(
                "GET /remote.php/dav/files/root/big.bin HTTP/1.1\r\nHost: {HOST}\r\nAuthorization: {authorization}\r\n\r\n"
            );
            let upload = format!(
                "PUT /remote.php/dav/files/root/stalled{number}.bin HTTP/1.1\r\nHost: {HOST}\r\nAuthorization: {authorization}\r\nContent-Length: {BIG_BYTES}\r\n\r\n"
            );
            opening.push(tokio::spawn(connect_and_send(port, download, Vec::new())));
            opening.push(tokio::spawn(connect_and_send(
                port,
                upload,
                vec![b'x'; PARTIAL_BODY],
            )));
        }
        for socket in opening {
            sockets.push(socket.await.expect("socket task"));
        }
    }

    sockets
}

async fn timed(server: &mut Running, request: Request) -> (u16, Duration) {
    let started = Instant::now();
    let (status, _) = server.send(request).await;

    (status, started.elapsed())
}

async fn prepare(server: &mut Running) -> String {
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    let (status, body) = server
        .send(Request::post("/account/apps").json(&json!({"name": "stall"})))
        .await;
    assert_eq!(status, 201);
    let secret = serde_json::from_str::<Value>(&body).expect("json")["secret"]
        .as_str()
        .expect("secret")
        .to_owned();
    let authorization = basic("root", &secret);
    let put = Request::new("PUT", "/remote.php/dav/files/root/big.bin")
        .header("authorization", authorization.clone())
        .body("b".repeat(BIG_BYTES));
    assert_eq!(server.send(put).await.0, 201);

    authorization
}

async fn probe(server: &mut Running, authorization: &str, name: &str) -> [(u16, Duration); 3] {
    let status = timed(server, Request::get("/status.php")).await;
    let login = Request::post("/login").json(&json!({"login": "root", "password": PASSWORD}));
    let login = timed(server, login).await;
    let small = Request::new("PUT", &format!("/remote.php/dav/files/root/{name}.txt"))
        .header("authorization", authorization)
        .body("small");

    [status, login, timed(server, small).await]
}

async fn stays_responsive(server: &mut Running, authorization: &str, calm: Duration) {
    let allowed = QUICK + calm * 4;
    let probes = probe(server, authorization, "small").await;
    for ((status, elapsed), expected) in probes.into_iter().zip([200, 302, 201]) {
        assert_eq!(
            (status, elapsed < allowed),
            (expected, true),
            "took {elapsed:?}, allowed {allowed:?} (calm {calm:?})"
        );
    }
}

async fn was_cut_off(mut socket: TcpStream) -> bool {
    let started = Instant::now();
    let mut left = 0;
    let mut buffer = vec![0_u8; 64 * 1024];
    while let Ok(Ok(taken @ 1..)) =
        tokio::time::timeout_at((started + TIME_TO_DRAIN).into(), socket.read(&mut buffer)).await
    {
        left += taken;
    }
    left < BIG_BYTES && started.elapsed() < TIME_TO_DRAIN
}

async fn still_served(sockets: Vec<TcpStream>) -> usize {
    let mut endings = tokio::task::JoinSet::new();
    for socket in sockets {
        endings.spawn(was_cut_off(socket));
    }
    let endings = endings.join_all().await;
    endings.iter().filter(|was_cut_off| !**was_cut_off).count()
}

async fn calm_latency(server: &mut Running, authorization: &str) -> Duration {
    probe(server, authorization, "calm")
        .await
        .iter()
        .map(|(_, elapsed)| *elapsed)
        .max()
        .unwrap_or_default()
}

#[cfg_attr(
    target_os = "macos",
    ignore = "exhausts the network buffers of macOS, run on Linux or with STALLED_EACH small"
)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stalled_transfers_neither_exhaust_threads_nor_memory_and_end_after_the_idle_timeout() {
    let _ = rlimit::increase_nofile_limit(65_536);
    let mut server = Running::start_with(&[
        ("SERVER_IDLE_TIMEOUT", IDLE_LIMIT.as_secs().to_string()),
        ("DB_MAX_CONNECTIONS", "12".to_owned()),
        ("TRANSFERS_PER_ACCOUNT", "5000".to_owned()),
        ("TRANSFERS_PER_ADDRESS", "5000".to_owned()),
    ])
    .await;
    let authorization = prepare(&mut server).await;
    let baseline = resident_kb(server.child.id());
    let calm = calm_latency(&mut server, &authorization).await;

    let sockets = open_stalled(server.port, &authorization).await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    let loaded = resident_kb(server.child.id());
    stays_responsive(&mut server, &authorization, calm).await;
    assert!(
        loaded < MEMORY_CAP_KB,
        "{} stalled transfers hold {} MB (baseline {} MB)",
        sockets.len(),
        loaded / 1024,
        baseline / 1024
    );

    tokio::time::sleep(LONG_SILENCE).await;
    let open = still_served(sockets).await;
    assert_eq!(
        open, 0,
        "{open} stalled connections were still open after the idle timeout"
    );
    let after = resident_kb(server.child.id());
    assert!(
        after < MEMORY_CAP_KB,
        "memory after release was {} MB, baseline {} MB, loaded {} MB",
        after / 1024,
        baseline / 1024,
        loaded / 1024
    );
    assert!(
        after < loaded + loaded / 4,
        "memory grew from {} MB to {} MB",
        loaded / 1024,
        after / 1024
    );
    assert_eq!(server.send(Request::get("/status.php")).await.0, 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_account_cannot_hold_more_simultaneous_transfers_than_its_cap() {
    let mut server = Running::start_with(&[
        ("TRANSFERS_PER_ACCOUNT", "10".to_owned()),
        ("TRANSFERS_PER_ADDRESS", "50".to_owned()),
    ])
    .await;
    let authorization = prepare(&mut server).await;

    let mut sockets = Vec::new();
    for _ in 0..30 {
        let download = format!(
            "GET /remote.php/dav/files/root/big.bin HTTP/1.1\r\nHost: {HOST}\r\nAuthorization: {authorization}\r\n\r\n"
        );
        sockets.push(connect_and_send(server.port, download, Vec::new()).await);
    }
    let mut served = 0;
    let mut refused = 0;
    for socket in &mut sockets {
        let mut head = vec![0_u8; 12];
        let read = tokio::time::timeout(Duration::from_secs(5), socket.read_exact(&mut head)).await;
        match (read, head.as_slice()) {
            (Ok(Ok(_)), b"HTTP/1.1 200") => served += 1,
            (Ok(Ok(_)), b"HTTP/1.1 429") => refused += 1,
            _ => {}
        }
    }
    assert_eq!((served, refused), (10, 20));

    let login = Request::post("/login").json(&json!({"login": "root", "password": PASSWORD}));
    assert_eq!(server.send(login).await.0, 302);
    drop(sockets);
}
