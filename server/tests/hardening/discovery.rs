use acloud_outbound::Policy;
use app::identity::oidc::{Oidc, OidcError};
use laravel::testing::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::support;

async fn endless_body(listener: TcpListener) -> usize {
    let (mut socket, _) = listener.accept().await.expect("accept");
    let mut request = [0_u8; 2048];
    let _ = socket.read(&mut request).await;
    let head =
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\n\r\n";
    if socket.write_all(head.as_bytes()).await.is_err() {
        return 0;
    }
    let chunk = format!("{:x}\r\n{}\r\n", 65_536, "a".repeat(65_536));
    let mut sent = 0;
    while sent < 256 * 1024 * 1024 {
        if socket.write_all(chunk.as_bytes()).await.is_err() {
            break;
        }
        sent += 65_536;
    }

    sent
}

#[laravel::test(app = support::app)]
async fn a_huge_discovery_document_is_cut_off_while_it_is_read(app: Application) {
    let _ = &app;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("address").port();
    let server = tokio::spawn(endless_body(listener));
    let oidc = Oidc::new(Policy::chosen_by_an_administrator()).expect("a client");

    let outcome = oidc
        .discover_issuer(&format!("http://127.0.0.1:{port}"))
        .await;

    assert!(
        matches!(outcome, Err(OidcError::Provider(ref reason)) if reason.contains("too large")),
        "{outcome:?}"
    );
    let sent = server.await.expect("server");
    assert!(
        sent < 64 * 1024 * 1024,
        "the body was read to the end: {sent}"
    );
}

#[laravel::test(app = support::app)]
async fn a_redirect_to_the_inside_is_not_followed(_app: Application) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.expect("accept");
        let mut request = [0_u8; 2048];
        let _ = socket.read(&mut request).await;
        let answer = "HTTP/1.1 302 Found\r\nlocation: http://169.254.169.254/\r\n\
                      content-length: 0\r\nconnection: close\r\n\r\n";
        let _ = socket.write_all(answer.as_bytes()).await;
    });
    let oidc = Oidc::new(Policy::chosen_by_an_administrator()).expect("a client");

    let outcome = oidc.discover_issuer(&format!("http://{address}")).await;

    assert!(
        matches!(outcome, Err(OidcError::Provider(ref reason)) if reason.contains("302")),
        "{outcome:?}"
    );
}
