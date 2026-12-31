#![expect(clippy::expect_used)]

use std::time::Duration;

use crate::client::Request;
use crate::running::{HOST, PASSWORD, Running};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const PATIENCE: Duration = Duration::from_secs(30);
const LAST_PAGE: &str = "/account/security";

async fn listens(server: &Running, accept: &str) -> TcpStream {
    let cookie = server
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
    let request = format!(
        "GET /news/stream HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nAccept: {accept}\r\nCookie: {cookie}\r\n\r\n"
    );
    let mut stream = TcpStream::connect(("127.0.0.1", server.port))
        .await
        .expect("connect");
    stream.write_all(request.as_bytes()).await.expect("send");
    let greeted = async {
        let mut heard = String::new();
        let mut buffer = [0; 1024];
        while !heard.contains("event: hello") {
            let read = stream.read(&mut buffer).await.expect("the stream");
            assert!(read > 0, "the stream ended: {heard}");
            heard.push_str(&String::from_utf8_lossy(&buffer[..read]));
        }
    };
    tokio::time::timeout(PATIENCE, greeted)
        .await
        .expect("a greeting");
    stream
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_without_a_referer_leads_back_to_the_last_page_and_never_into_a_stream() {
    let mut server = Running::start_with(&[]).await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);

    for accept in ["text/event-stream", "*/*"] {
        assert_eq!(server.send(Request::get(LAST_PAGE)).await.0, 200);
        let _stream = listens(&server, accept).await;

        let changed = server
            .send_reply(Request::post("/notifications/read").json(&json!({})))
            .await;

        let leads_to = changed
            .head
            .lines()
            .find_map(|line| line.strip_prefix("location: "))
            .unwrap_or_default();
        assert!(
            leads_to.ends_with(LAST_PAGE),
            "{accept}: {} to {leads_to:?}",
            changed.status
        );
    }
}
