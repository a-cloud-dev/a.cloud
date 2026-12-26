use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::sso::keycloak;
use crate::support;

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

pub async fn provider() -> (String, Arc<AtomicUsize>) {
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

fn callback_of(begun: &TestResponse) -> String {
    let address = url::Url::parse(begun.header("location").expect("address")).expect("url");
    let state = address
        .query_pairs()
        .find(|(name, _)| name == "state")
        .map(|(_, value)| value.into_owned())
        .expect("state");
    format!("/auth/sso/keycloak/callback?code=once&state={state}")
}

#[laravel::test(app = keycloak::app)]
async fn the_answer_of_a_provider_is_redeemed_once_also_when_it_arrives_twice_at_once(
    app: Application,
) {
    let (issuer, redeemed) = provider().await;
    keycloak::add_provider(&app, json!({"issuer": issuer})).await;
    let begun = app.get("/auth/sso/keycloak/redirect").await;
    let callback = callback_of(&begun);

    tokio::join!(
        async { app.get(&callback).with_cookies_from(&begun).await },
        async { app.get(&callback).with_cookies_from(&begun).await }
    );

    assert_eq!(redeemed.load(Ordering::SeqCst), 1);
}

#[laravel::test(app = keycloak::app)]
async fn an_ended_sign_in_finishes_no_link_to_a_provider(app: Application) {
    let (issuer, redeemed) = provider().await;
    keycloak::add_provider(&app, json!({"issuer": issuer})).await;
    let ann = support::member(&app, "ann", false).await;
    let signed_in = app
        .post("/login")
        .form([("login", "ann"), ("password", support::PASSWORD)])
        .await;
    let begun = app
        .post("/account/sso/keycloak/link")
        .with_cookies_from(&signed_in)
        .await;
    let device = signed_in.session("device").expect("a listed sign-in");
    let device = device.as_str().expect("a token");
    let cloud = keycloak::cloud(&app).await;
    let ended = cloud.identity.sessions.take(ann.user.id, device).await;
    assert!(ended.expect("ended").is_some());

    app.get(callback_of(&begun))
        .with_cookies_from(&begun)
        .await
        .assert_guest();

    assert_eq!(redeemed.load(Ordering::SeqCst), 0);
}

async fn begin(app: &Application, method: &str, path: &str, host: u16) -> u16 {
    let address = std::net::Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 0, 0, 0, host);
    let request = if method == "GET" {
        app.get(path)
    } else {
        app.post(path)
            .json(json!({"login": format!("person-{host}")}))
    };
    request.with_ip(address).await.status().as_u16()
}

#[laravel::test(app = keycloak::app)]
async fn sign_ins_begin_a_limited_number_of_times_for_a_network(app: Application) {
    app.freeze_time();
    for (method, path) in [
        ("GET", "/auth/sso/nobody/redirect"),
        ("POST", "/login/passkey/options"),
        ("POST", "/login/challenge/passkey/options"),
    ] {
        for host in 1..=60 {
            assert_ne!(begin(&app, method, path, host).await, 429, "{path} {host}");
        }
        assert_eq!(begin(&app, method, path, 61).await, 429, "{path}");
    }

    app.get("/auth/sso/nobody/redirect")
        .with_ip(std::net::Ipv6Addr::new(0x2001, 0xdb8, 1, 3, 0, 0, 0, 1))
        .await
        .assert_status(404);
}
