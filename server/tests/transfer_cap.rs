#![expect(dead_code, clippy::expect_used)]

#[path = "binary_http/client.rs"]
mod client;
#[cfg(test)]
mod free_ports;
#[path = "binary_http/running.rs"]
mod running;
mod support;

use std::time::Duration;

use client::Request;
use running::{HOST, PASSWORD, Running, basic};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SOCKET_BUFFER: u32 = 8 * 1024;
const BIG_BYTES: usize = 32 * 1024 * 1024;

async fn connect_and_send(port: u16, head: String) -> TcpStream {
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
    stream.write_all(head.as_bytes()).await.expect("send");

    stream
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
        sockets.push(connect_and_send(server.port, download).await);
    }
    let mut served = 0;
    let mut refused = 0;
    for socket in &mut sockets {
        let mut head = vec![0_u8; 12];
        let read =
            tokio::time::timeout(Duration::from_secs(30), socket.read_exact(&mut head)).await;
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
