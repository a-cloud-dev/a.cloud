use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use laravel::testing::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::sso::keycloak;

const SLOW: Duration = Duration::from_secs(1);

async fn answer(mut stream: TcpStream, issuer: String, redeemed: Arc<AtomicUsize>) {
    let mut buffer = [0; 4096];
    let read = stream.read(&mut buffer).await.expect("a request");
    let asked = String::from_utf8_lossy(&buffer[..read]).into_owned();
    let (status, body) = if asked.starts_with("POST /token") {
        redeemed.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(SLOW).await;
        ("400 Bad Request", json!({"error": "invalid_grant"}))
    } else {
        (
            "200 OK",
            json!({
                "issuer": issuer,
                "authorization_endpoint": format!("{issuer}/authorize"),
                "token_endpoint": format!("{issuer}/token"),
                "jwks_uri": format!("{issuer}/keys"),
                "id_token_signing_alg_values_supported": ["RS256"],
            }),
        )
    };
    let body = body.to_string();
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(reply.as_bytes()).await.expect("a reply");
}

async fn provider() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let issuer = format!("http://{}", listener.local_addr().expect("address"));
    let redeemed = Arc::new(AtomicUsize::new(0));
    let (address, count) = (issuer.clone(), Arc::clone(&redeemed));
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(answer(stream, address.clone(), Arc::clone(&count)));
        }
    });
    (issuer, redeemed)
}

#[laravel::test(app = keycloak::app)]
async fn the_answer_of_a_provider_is_redeemed_once_also_when_it_arrives_twice_at_once(
    app: Application,
) {
    let (issuer, redeemed) = provider().await;
    keycloak::add_provider(&app, json!({"issuer": issuer})).await;
    let begun = app.get("/auth/sso/keycloak/redirect").await;
    let address = url::Url::parse(begun.header("location").expect("address")).expect("url");
    let state = address
        .query_pairs()
        .find(|(name, _)| name == "state")
        .map(|(_, value)| value.into_owned())
        .expect("state");
    let callback = format!("/auth/sso/keycloak/callback?code=once&state={state}");

    tokio::join!(
        async { app.get(&callback).with_cookies_from(&begun).await },
        async { app.get(&callback).with_cookies_from(&begun).await }
    );

    assert_eq!(redeemed.load(Ordering::SeqCst), 1);
}
