#![expect(dead_code, clippy::expect_used)]

#[path = "binary_http/client.rs"]
mod client;
#[path = "binary_http/running.rs"]
mod running;
mod support;

use std::time::Duration;

use client::{Reply, Request};
use running::{HOST, PASSWORD, Running, basic};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const DECLARED: usize = 1024 * 1024;
const SENT: usize = 2 * 1024;
const ANSWERED_WITHIN: Duration = Duration::from_secs(20);

enum Body {
    Stalls,
    EndsEarly,
}

async fn broken_upload(port: u16, method: &str, path: &str, headers: &str, body: Body) -> u16 {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nConnection: close\r\n{headers}Content-Length: {DECLARED}\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await.expect("head");
    stream.write_all(&[b'x'; SENT]).await.expect("body");
    if matches!(body, Body::EndsEarly) {
        stream.shutdown().await.expect("end of the body");
    }
    let mut raw = Vec::new();
    tokio::time::timeout(ANSWERED_WITHIN, stream.read_to_end(&mut raw))
        .await
        .expect("an answer in time")
        .expect("the answer");

    Reply::parse(&raw).status
}

async fn root_folder(server: &mut Running, authorization: &str) -> u64 {
    let ask = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><oc:fileid/></d:prop></d:propfind>"#;
    let request = Request::new("PROPFIND", "/remote.php/dav/files/root/")
        .header("authorization", authorization)
        .header("depth", "0")
        .body(ask);
    let (status, body) = server.send(request).await;
    assert_eq!(status, 207);

    body.split_once("<oc:fileid>")
        .and_then(|(_, rest)| rest.split_once('<'))
        .and_then(|(id, _)| id.parse().ok())
        .expect("the id of the folder")
}

async fn signed_in(server: &mut Running) -> ([String; 3], u64) {
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    let app = Request::post("/account/apps").json(&json!({"name": "stall"}));
    let (status, body) = server.send(app).await;
    assert_eq!(status, 201);
    let secret = serde_json::from_str::<Value>(&body).expect("json");
    let secret = secret["secret"].as_str().expect("secret");
    let authorization = basic("root", secret);
    let folder = root_folder(server, &authorization).await;
    let dav = format!("Authorization: {authorization}\r\n");
    let made = Request::new("MKCOL", "/remote.php/dav/uploads/root/broken")
        .header("authorization", authorization.clone());
    assert_eq!(server.send(made).await.0, 201);
    let cookie = server
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
    let web = format!("Cookie: {cookie}\r\nAccept: application/json\r\n");
    let login = Request::post("/_matrix/client/v3/login").json(&json!({
        "type": "m.login.password",
        "identifier": {"type": "m.id.user", "user": "root"},
        "password": PASSWORD,
    }));
    let (status, body) = server.send(login).await;
    assert_eq!(status, 200);
    let token = serde_json::from_str::<Value>(&body).expect("json");
    let token = token["access_token"].as_str().expect("a token");
    let chat = format!("Authorization: Bearer {token}\r\n");
    ([dav, web, chat], folder)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upload_that_stalls_or_is_cut_short_is_the_fault_of_the_client() {
    let mut server = Running::start_with(&[("SERVER_IDLE_TIMEOUT", "2".to_owned())]).await;
    let ([dav, web, chat], folder) = signed_in(&mut server).await;
    let dav_file = "/remote.php/dav/files/root/stalled.bin".to_owned();
    let dav_chunk = "/remote.php/dav/uploads/root/broken/00001".to_owned();
    let paths = [
        ("PUT", dav_file, &dav),
        ("PUT", dav_chunk, &dav),
        (
            "PUT",
            format!("/files?parentId={folder}&name=stalled.bin"),
            &web,
        ),
        ("POST", "/_matrix/media/v3/upload".to_owned(), &chat),
    ];

    let mut answers = Vec::new();
    for (method, path, headers) in &paths {
        let stalled = broken_upload(server.port, method, path, headers, Body::Stalls).await;
        let cut = broken_upload(server.port, method, path, headers, Body::EndsEarly).await;
        answers.push((path.clone(), stalled, cut));
    }

    let log = std::fs::read_to_string(&server.log).expect("the log");
    let errors: Vec<&str> = log.lines().filter(|line| line.contains("ERROR")).collect();
    assert_eq!(
        answers
            .iter()
            .map(|(path, stalled, cut)| (path.as_str(), *stalled, *cut))
            .collect::<Vec<_>>(),
        paths
            .iter()
            .map(|(_, path, _)| (path.as_str(), 408, 400))
            .collect::<Vec<_>>(),
        "{errors:#?}"
    );
    assert_eq!(errors, Vec::<&str>::new());
}
