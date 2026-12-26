use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::client::{Reply, Request};
use crate::running::{HOST, PASSWORD, Running};

pub const APP_KEY: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const UNDER_WAY: Duration = Duration::from_millis(700);
const SENT_AT_FIRST: usize = 5;

pub type Cookies = Vec<(String, String)>;

pub struct Held {
    stream: TcpStream,
    rest: Vec<u8>,
}

impl Held {
    pub async fn open(server: &Running, path: &str, body: &str) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", server.port))
            .await
            .expect("connect");
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nConnection: close\r\nAccept: application/json\r\nContent-Type: application/json\r\nCookie: {}\r\nContent-Length: {}\r\n\r\n",
            line(&server.cookies),
            body.len()
        );
        let (first, rest) = body.as_bytes().split_at(SENT_AT_FIRST);
        stream.write_all(head.as_bytes()).await.expect("head");
        stream.write_all(first).await.expect("some of the body");
        tokio::time::sleep(UNDER_WAY).await;
        Self {
            stream,
            rest: rest.to_vec(),
        }
    }

    pub async fn end(mut self) -> Reply {
        self.stream.write_all(&self.rest).await.expect("the rest");
        let mut raw = Vec::new();
        self.stream.read_to_end(&mut raw).await.expect("an answer");
        Reply::parse(&raw)
    }
}

fn line(cookies: &Cookies) -> String {
    cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

pub async fn is_let_in(server: &mut Running, cookies: &Cookies) -> bool {
    let kept = std::mem::replace(&mut server.cookies, cookies.clone());
    let request = Request::get("/account/sessions").header("accept", "application/json");
    let status = server.exchange(request).await.expect("an answer").status;
    server.cookies = kept;
    status == 200
}

pub async fn sign_in(server: &mut Running) -> Cookies {
    server.cookies.clear();
    let request = Request::post("/login")
        .json(&json!({"login": "root", "password": PASSWORD, "remember": true}));
    assert_eq!(server.send(request).await.0, 302);
    let cookies = server.cookies.clone();
    assert!(is_let_in(server, &cookies).await);
    cookies
}

pub async fn started() -> Running {
    let mut server = Running::start_with(&[("APP_KEY", APP_KEY.to_owned())]).await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    server
}
