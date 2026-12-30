#![expect(clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use crate::client;
use crate::running;
use acloud_base::notices::Notice;
use acloud_core::testing::notices::tell;
use acloud_core::{Cloud, CloudConfig};
use client::Request;
use running::{PASSWORD, Running};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const APP_KEY: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const AT_ONCE: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(30);
const LONG_BEFORE_IT_ENDS: Duration = Duration::from_secs(30);

struct Listening {
    stream: TcpStream,
    heard: String,
}

impl Listening {
    async fn open(server: &Running) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", server.port))
            .await
            .expect("connect");
        let cookie = server
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        let request = format!(
            "GET /news/stream HTTP/1.1\r\nHost: {}\r\nSec-Fetch-Site: same-origin\r\nAccept: text/event-stream\r\nCookie: {cookie}\r\n\r\n",
            running::HOST
        );
        stream.write_all(request.as_bytes()).await.expect("send");
        let mut listening = Self {
            stream,
            heard: String::new(),
        };
        listening.until("event: hello", PATIENCE).await;
        listening
    }

    async fn until(&mut self, wanted: &str, patience: Duration) -> Duration {
        self.until_heard(1, wanted, patience).await
    }

    async fn until_heard(&mut self, times: usize, wanted: &str, patience: Duration) -> Duration {
        let started = Instant::now();
        let mut buffer = [0; 1024];
        while self.count(wanted) < times {
            let left = patience.saturating_sub(started.elapsed());
            let read = tokio::time::timeout(left, self.stream.read(&mut buffer))
                .await
                .unwrap_or_else(|_| panic!("no `{wanted}` in: {}", self.heard))
                .expect("read");
            assert!(read > 0, "closed before `{wanted}`: {}", self.heard);
            self.heard
                .push_str(&String::from_utf8_lossy(&buffer[..read]));
        }
        started.elapsed()
    }

    async fn ends(&mut self, patience: Duration) -> Duration {
        let started = Instant::now();
        let mut buffer = [0; 1024];
        loop {
            if self.heard.contains("\r\n0\r\n\r\n") {
                return started.elapsed();
            }
            let left = patience.saturating_sub(started.elapsed());
            let read = tokio::time::timeout(left, self.stream.read(&mut buffer))
                .await
                .unwrap_or_else(|_| panic!("still open: {}", self.heard))
                .expect("read");
            if read == 0 {
                return started.elapsed();
            }
            self.heard
                .push_str(&String::from_utf8_lossy(&buffer[..read]));
        }
    }

    fn count(&self, wanted: &str) -> usize {
        self.heard.matches(wanted).count()
    }
}

fn signal(server: &Running, name: &str) {
    let sent = std::process::Command::new("kill")
        .args([&format!("-{name}"), &server.child.id().to_string()])
        .status();
    assert!(sent.expect("kill").success());
}

async fn signed_in(server: &mut Running, login: &str) {
    server.cookies.clear();
    let request = Request::post("/login").json(&json!({"login": login, "password": PASSWORD}));
    assert_eq!(server.send(request).await.0, 302);
    assert_eq!(server.send(Request::get("/home")).await.0, 200);
}

async fn two_nodes() -> (Running, Running, Cloud, i64) {
    let mut first = Running::start_with(&[("APP_KEY", APP_KEY.to_owned())]).await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(first.send(setup).await.0, 302);
    signed_in(&mut first, "root").await;
    let second = first.beside().await;
    let url = first
        .environment
        .iter()
        .find(|(name, _)| *name == "DATABASE_URL")
        .map(|(_, url)| url.clone())
        .expect("the database of the test");
    let config = CloudConfig {
        database_url: url,
        data: std::env::temp_dir(),
        max_connections: 2,
        app_key: APP_KEY.to_owned(),
    };
    let writer = Cloud::open(&config).await.expect("a writer");
    let root = writer
        .users
        .find_by_username("root")
        .await
        .expect("root")
        .id;
    (first, second, writer, root)
}

async fn notice(writer: &Cloud, user: i64, title: &str) {
    let notification = Notice {
        app: "files",
        kind: "shared",
        title,
        details: std::collections::BTreeMap::new(),
        href: Some("/files"),
    };
    tell(&writer.base, user, &notification)
        .await
        .expect("a notice");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notice_written_elsewhere_is_heard() {
    let (_first, second, writer, root) = two_nodes().await;
    let mut listening = Listening::open(&second).await;

    notice(&writer, root, "one").await;
    listening.until("event: news", LONG_BEFORE_IT_ENDS).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn notices_close_together_are_one_message() {
    let (mut first, second, writer, root) = two_nodes().await;
    let mut listening = Listening::open(&second).await;

    signal(&second, "STOP");
    for title in ["one", "two", "three"] {
        notice(&writer, root, title).await;
    }
    signal(&second, "CONT");
    listening.until("event: news", PATIENCE).await;
    notice(&writer, root, "four").await;
    listening.until_heard(2, "event: news", PATIENCE).await;
    assert_eq!(first.send(Request::post("/logout")).await.0, 302);
    listening.ends(PATIENCE).await;

    assert_eq!(listening.count("event: news"), 2, "{}", listening.heard);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ended_session_closes_its_stream_at_once() {
    let (mut first, second, _writer, _root) = two_nodes().await;
    let mut listening = Listening::open(&second).await;

    assert_eq!(first.send(Request::post("/logout")).await.0, 302);
    listening.ends(LONG_BEFORE_IT_ENDS).await;

    assert!(
        listening.heard.contains("event: gone"),
        "{}",
        listening.heard
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deactivated_account_closes_its_stream_at_once() {
    let (mut first, mut second, writer, _root) = two_nodes().await;
    let grace = acloud_core::users::NewUser {
        username: "grace".to_owned(),
        display_name: "Grace".to_owned(),
        email: None,
        password: PASSWORD.to_owned(),
        is_admin: false,
        quota_bytes: None,
    };
    let user = writer
        .users
        .create(&acloud_core::iam::By::System("test"), grace)
        .await
        .expect("grace");
    signed_in(&mut first, "grace").await;
    second.cookies.clone_from(&first.cookies);
    let mut listening = Listening::open(&second).await;

    let update = acloud_core::users::UserUpdate {
        display_name: user.display_name,
        email: user.email,
        is_admin: false,
        is_disabled: true,
        quota_bytes: user.quota_bytes,
    };
    writer
        .users
        .update(&acloud_core::iam::By::System("test"), user.id, &update)
        .await
        .expect("deactivated");

    listening.ends(LONG_BEFORE_IT_ENDS).await;

    assert!(
        listening.heard.contains("event: gone"),
        "{}",
        listening.heard
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stream_needs_a_signed_in_person() {
    let server = Running::start().await;

    let reply = server
        .exchange(Request::get("/news/stream").header("accept", "application/json"))
        .await
        .expect("an answer");

    assert_eq!(reply.status, 401);
}

fn resident_kib(process: u32) -> u64 {
    let found = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &process.to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&found.stdout)
        .trim()
        .parse()
        .expect("a number")
}

async fn page_time(server: &mut Running) -> Duration {
    let mut times = Vec::new();
    for _ in 0..50 {
        let started = Instant::now();
        assert_eq!(server.send(Request::get("/home")).await.0, 200);
        times.push(started.elapsed());
    }
    times.sort();
    times[times.len() / 2]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement: run alone with --nocapture"]
async fn five_hundred_open_streams_on_one_node() {
    let (mut first, _second, writer, root) = two_nodes().await;
    let _warm = Listening::open(&first).await;
    page_time(&mut first).await;
    let before = (resident_kib(first.child.id()), page_time(&mut first).await);

    let mut open = Vec::new();
    for _ in 0..500 {
        open.push(Listening::open(&first).await);
    }
    tokio::time::sleep(AT_ONCE).await;
    let after = (resident_kib(first.child.id()), page_time(&mut first).await);

    let started = Instant::now();
    notice(&writer, root, "one").await;
    for listening in &mut open {
        listening.until("event: news", PATIENCE).await;
    }
    println!(
        "memory {} -> {} KiB, {} KiB each; page {:?} -> {:?}; all 500 heard after {:?}",
        before.0,
        after.0,
        (after.0.saturating_sub(before.0)) / 500,
        before.1,
        after.1,
        started.elapsed()
    );
}
