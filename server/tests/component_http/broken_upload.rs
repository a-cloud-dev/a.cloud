use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::pages::installed;
use crate::client::{Reply, Request};
use crate::running::{HOST, PASSWORD, Running};

async fn broken(server: &Running, is_cut_short: bool) -> u16 {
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
        "POST /apps/page-probe/uploads?name=half.bin HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nConnection: close\r\nCookie: {cookie}\r\nx-acloud-zone: admin\r\nAccept: application/json\r\nContent-Type: application/octet-stream\r\nContent-Length: 1048576\r\n\r\nhalf"
    );
    stream.write_all(head.as_bytes()).await.expect("head");
    if is_cut_short {
        stream.shutdown().await.expect("end of the body");
    }
    let mut raw = Vec::new();
    tokio::time::timeout(Duration::from_secs(20), stream.read_to_end(&mut raw))
        .await
        .expect("an answer in time")
        .expect("the answer");

    Reply::parse(&raw).status
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a package built with fixtures/page-probe/build.sh"]
async fn a_broken_upload_to_a_plugin_is_the_fault_of_the_client() {
    let path = std::env::var("ACLOUD_PAGE_PACKAGE").expect("ACLOUD_PAGE_PACKAGE");
    let package = std::fs::read(path).expect("the built package");
    let (world, _shelf) = installed(package).await;
    let mut environment = world.database.environment().to_vec();
    environment.push(("SERVER_IDLE_TIMEOUT", "2".to_owned()));
    let mut server = Running::start_with(&environment).await;
    let login =
        Request::post("/login").json(&json!({"login": "component-member", "password": PASSWORD}));
    assert_eq!(server.send(login).await.0, 302);

    assert_eq!(
        (broken(&server, false).await, broken(&server, true).await),
        (408, 400)
    );
    let log = std::fs::read_to_string(&server.log).expect("the log");
    assert!(!log.contains("ERROR"), "{log}");
}
