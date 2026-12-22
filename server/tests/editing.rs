#![expect(clippy::expect_used, clippy::panic)]

use crate::client;
use crate::running;
#[path = "editing/corpus.rs"]
mod corpus;
#[path = "editing/more.rs"]
mod more;
#[path = "editing/replay.rs"]
mod replay;
#[path = "editing/replay_kinds.rs"]
mod replay_kinds;
#[path = "editing/replay_pdf.rs"]
mod replay_pdf;
#[path = "editing/saves.rs"]
mod saves;

use std::time::Duration;

use client::Request;
use running::{HOST, PASSWORD, Running, command};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn json_of(body: &str) -> Value {
    serde_json::from_str(body).expect("json")
}

fn page_props(html: &str) -> Value {
    let marker = "<script data-page=\"app\" type=\"application/json\">";
    let start = html.find(marker).expect("an inertia page") + marker.len();
    let end = html[start..].find("</script>").expect("end") + start;
    let json = html[start..end]
        .replace("\\u0022", "\"")
        .replace("\\u003C", "<")
        .replace("\\u003E", ">")
        .replace("\\u0026", "&");
    serde_json::from_str::<Value>(&json).expect("page json")["props"].clone()
}

async fn sign_in(server: &mut Running, login: &str) {
    server.cookies.clear();
    let request = Request::post("/login").json(&json!({"login": login, "password": PASSWORD}));
    assert_eq!(server.send(request).await.0, 302, "sign in as {login}");
}

async fn make_member(server: &Running, name: &str) {
    let made = command(&server.environment)
        .args([
            "user:create",
            name,
            "--display-name",
            name,
            "--password",
            PASSWORD,
        ])
        .status()
        .expect("user:create");
    assert!(made.success());
}

struct World {
    server: Running,
    file: i64,
    folder: i64,
}

async fn world() -> World {
    let mut server = Running::start().await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    make_member(&server, "bob").await;
    make_member(&server, "carol").await;
    sign_in(&mut server, "root").await;
    let (_, html) = server.send(Request::get("/files")).await;
    let root = page_props(&html)["folder"]["id"].as_i64().expect("root");
    let made = Request::post("/files/folders").json(&json!({"parentId": root, "name": "Team"}));
    assert_eq!(server.send(made).await.0, 302);
    let (_, html) = server.send(Request::get("/files")).await;
    let folder = page_props(&html)["entries"]["data"][0]["id"]
        .as_i64()
        .expect("folder");
    let upload = Request::new("PUT", &format!("/files?parentId={folder}&name=notes.docx"))
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .bytes(b"base".to_vec());
    let (status, body) = server.send(upload).await;
    assert_eq!(status, 201, "{body}");
    let file = json_of(&body)["id"].as_i64().expect("file");
    World {
        server,
        file,
        folder,
    }
}

async fn share(server: &mut Running, folder: i64, login: &str, role: &str) -> i64 {
    let (_, body) = server
        .send(
            Request::get(&format!("/share-targets?q={login}")).header("accept", "application/json"),
        )
        .await;
    let user = json_of(&body)["people"][0]["id"].as_i64().expect("user");
    let terms = json!({"grantee": {"kind": "user", "id": user}, "role": role, "expiresAt": null, "password": null});
    let (status, body) = server
        .send(Request::post(&format!("/files/{folder}/shares")).json(&terms))
        .await;
    assert_eq!(status, 201, "{body}");
    json_of(&body)["id"].as_i64().expect("share")
}

struct Stream {
    socket: TcpStream,
    buffer: String,
    status: u16,
}

impl Stream {
    async fn open(server: &Running, path: &str) -> Self {
        let mut socket = TcpStream::connect(("127.0.0.1", server.port))
            .await
            .expect("connect");
        let cookie = server
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        let head = format!(
            "GET {path} HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nAccept: text/event-stream\r\nCookie: {cookie}\r\n\r\n"
        );
        socket.write_all(head.as_bytes()).await.expect("write");
        let mut stream = Self {
            socket,
            buffer: String::new(),
            status: 0,
        };
        stream.fill().await;
        stream.status = stream
            .buffer
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        stream
    }

    async fn fill(&mut self) -> bool {
        let mut chunk = [0_u8; 8192];
        match tokio::time::timeout(Duration::from_secs(10), self.socket.read(&mut chunk)).await {
            Ok(Ok(read)) if read > 0 => {
                self.buffer
                    .push_str(&String::from_utf8_lossy(&chunk[..read]));
                true
            }
            _ => false,
        }
    }

    async fn next(&mut self) -> Option<Value> {
        loop {
            if let Some(start) = self.buffer.find("data: ") {
                let rest = &self.buffer[start + 6..];
                if let Some(end) = rest.find('\n') {
                    let line = rest[..end].trim().to_owned();
                    self.buffer = rest[end..].to_owned();
                    if let Ok(value) = serde_json::from_str::<Value>(&line) {
                        return Some(value);
                    }
                    continue;
                }
            }
            if !self.fill().await {
                return None;
            }
        }
    }

    async fn until(&mut self, kind: &str) -> Value {
        while let Some(event) = self.next().await {
            if event["type"] == kind {
                return event;
            }
        }
        panic!("the stream ended before a {kind} event");
    }
}

fn append(id: &str, base: i64, text: &str) -> Value {
    json!({"clientOpId": id, "baseSeq": base, "command": "text.append", "params": {"text": text}})
}

async fn post_ops(
    server: &mut Running,
    file: i64,
    connection: &str,
    epoch: i64,
    ops: &[Value],
) -> (u16, Value) {
    let body = json!({"connection": connection, "epoch": epoch, "ops": ops});
    let reply = server
        .send_reply(Request::post(&format!("/editing/{file}/ops")).json(&body))
        .await;
    (
        reply.status,
        serde_json::from_str(&reply.body).unwrap_or(Value::Null),
    )
}

async fn open_at(server: &mut Running, file: i64) -> (Stream, Value) {
    let (_, body) = server
        .send(Request::get(&format!("/files/{file}")).header("accept", "application/json"))
        .await;
    let etag = json_of(&body)["etag"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut stream = Stream::open(server, &format!("/editing/{file}/stream?revision={etag}")).await;
    assert_eq!(stream.status, 200);
    let hello = stream.until("hello").await;
    (stream, hello)
}

#[tokio::test(flavor = "multi_thread")]
async fn two_editors_converge_through_the_stream_and_a_viewer_cannot_submit() {
    let mut w = world().await;
    share(&mut w.server, w.folder, "bob", "editor").await;
    share(&mut w.server, w.folder, "carol", "viewer").await;
    let file = w.file;
    let (mut ann_stream, ann_hello) = open_at(&mut w.server, file).await;
    let epoch = ann_hello["epoch"].as_i64().expect("epoch");
    let ann_conn = ann_hello["you"]["connection"]
        .as_str()
        .expect("conn")
        .to_owned();
    assert_eq!(ann_hello["permission"], "edit");

    sign_in(&mut w.server, "bob").await;
    let (mut bob_stream, bob_hello) = open_at(&mut w.server, file).await;
    let bob_conn = bob_hello["you"]["connection"]
        .as_str()
        .expect("conn")
        .to_owned();
    assert_eq!(bob_hello["roster"].as_array().expect("roster").len(), 2);
    assert_eq!(bob_hello["you"]["name"], "bob");
    let joined = ann_stream.until("presence").await;
    assert_eq!(joined["participant"]["name"], "bob");

    let (status, done) = post_ops(
        &mut w.server,
        file,
        &bob_conn,
        epoch,
        &[append("b1", 0, "B")],
    )
    .await;
    assert_eq!(status, 200, "{done}");
    sign_in(&mut w.server, "root").await;
    let (status, _) = post_ops(
        &mut w.server,
        file,
        &ann_conn,
        epoch,
        &[append("a1", 0, "A")],
    )
    .await;
    assert_eq!(status, 200);
    for stream in [&mut ann_stream, &mut bob_stream] {
        let mut seen = Vec::new();
        while seen.len() < 2 {
            let op = stream.until("op").await;
            seen.push((
                op["seq"].as_i64().expect("seq"),
                op["params"]["text"].as_str().expect("text").to_owned(),
            ));
        }
        assert_eq!(seen, [(1, "B".to_owned()), (2, "A".to_owned())]);
    }

    sign_in(&mut w.server, "carol").await;
    let (_, viewer_hello) = open_at(&mut w.server, file).await;
    assert_eq!(viewer_hello["permission"], "view");
    let (status, _) = post_ops(&mut w.server, file, "x", epoch, &[append("v1", 0, "no")]).await;
    assert_eq!(status, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_get_404_on_every_editing_route() {
    let mut w = world().await;
    let file = w.file;
    sign_in(&mut w.server, "carol").await;
    let stream = Stream::open(
        &w.server,
        &format!("/editing/{file}/stream?since=0&epoch=1"),
    )
    .await;
    assert_eq!(stream.status, 404);
    let (status, _) = post_ops(&mut w.server, file, "x", 1, &[append("1", 0, "no")]).await;
    assert_eq!(status, 404);
    let presence = Request::post(&format!("/editing/{file}/presence"))
        .json(&json!({"connection": "x", "focus": null}));
    let (status, body) = w.server.send(presence).await;
    assert_eq!(status, 404, "{body}");
    let checkpoint = Request::new(
        "PUT",
        &format!("/editing/{file}/checkpoint?epoch=1&upToSeq=0&revision=x"),
    )
    .bytes(b"x".to_vec());
    assert_eq!(w.server.send(checkpoint).await.0, 404);
}
