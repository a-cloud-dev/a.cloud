use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use acloud_outbound::{Lookup, Policy, Refused, Settings};
use async_trait::async_trait;
use reqwest::Method;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const LITERALS_INSIDE: [&str; 9] = [
    "https://127.0.0.1/",
    "https://10.0.0.5/realms/x",
    "https://169.254.169.254/latest/meta-data",
    "https://100.64.0.1/",
    "https://2130706433/",
    "https://[::1]/",
    "https://[fd00::1]/",
    "https://[::ffff:127.0.0.1]/",
    "https://[64:ff9b::7f00:1]/",
];

#[derive(Default)]
struct Turning {
    asked: AtomicUsize,
    first: Vec<IpAddr>,
    later: Vec<IpAddr>,
}

#[async_trait]
impl Lookup for Turning {
    async fn lookup(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
        let turn = self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(if turn == 0 {
            self.first.clone()
        } else {
            self.later.clone()
        })
    }
}

fn turning(first: [u8; 4], later: [u8; 4]) -> Arc<Turning> {
    Arc::new(Turning {
        first: vec![IpAddr::from(first)],
        later: vec![IpAddr::from(later)],
        ..Turning::default()
    })
}

async fn redirecting(to: &'static str) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut head = [0; 1024];
            let _ = stream.read(&mut head).await;
            let answer = format!(
                "HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    Ok(address)
}

#[test]
fn a_literal_address_inside_is_refused_before_a_request_is_built() {
    let client = Policy::public().client(Settings::default()).unwrap();
    for url in LITERALS_INSIDE {
        let refused = client.request(Method::GET, url).err();
        assert_eq!(refused, Some(Refused::Inside), "{url}");
    }
}

#[test]
fn inside_names_plain_http_and_credentials_are_refused() {
    let public = Policy::public();
    for url in [
        "https://localhost/",
        "https://sso.localhost/",
        "https://keycloak/",
        "https://idp.internal/",
        "https://NAS.LAN./",
    ] {
        assert_eq!(public.check(url), Err(Refused::Inside), "{url}");
    }
    assert_eq!(public.check("http://a.example/"), Err(Refused::Insecure));
    assert_eq!(public.check("ftp://a.example/"), Err(Refused::Insecure));
    assert_eq!(
        public.check("https://user:pw@a.example/"),
        Err(Refused::Credentials)
    );
    assert_eq!(public.check("not a url"), Err(Refused::Invalid));
    for url in [
        "https://accounts.google.com",
        "https://8.8.8.8/",
        "https://sso.example.com:8443/realms/main",
    ] {
        assert!(public.check(url).is_ok(), "{url}");
    }
}

#[test]
fn an_administrator_may_choose_this_machine_but_no_metadata_service() {
    let chosen = Policy::chosen_by_an_administrator();

    assert!(chosen.check("http://127.0.0.1:8080/realms/test").is_ok());
    assert!(chosen.check("http://localhost/").is_ok());
    assert!(chosen.check("https://[::1]/").is_ok());
    assert_eq!(chosen.check("ftp://127.0.0.1/"), Err(Refused::Insecure));
    for url in [
        "http://169.254.169.254/latest",
        "http://[::ffff:169.254.169.254]/latest",
    ] {
        assert_eq!(chosen.check(url), Err(Refused::Inside), "{url}");
    }
}

#[tokio::test]
async fn the_address_handed_out_is_the_one_that_was_checked() {
    let lookup = turning([93, 184, 215, 14], [127, 0, 0, 1]);
    let policy = Policy::public().looked_up_by(lookup);

    let first = policy.resolve("a.example", 443).await;
    let second = policy.resolve("a.example", 443).await;

    assert_eq!(first, Ok(vec!["93.184.215.14:443".parse().unwrap()]));
    assert_eq!(second, Err(Refused::Inside));
}

#[tokio::test]
async fn one_private_address_among_public_ones_refuses_the_name() {
    let lookup = Arc::new(Turning {
        first: vec![
            "93.184.215.14".parse().unwrap(),
            "10.0.0.1".parse().unwrap(),
        ],
        ..Turning::default()
    });
    let policy = Policy::public().looked_up_by(lookup);

    assert_eq!(policy.resolve("a.example", 443).await, Err(Refused::Inside));
}

#[tokio::test]
async fn a_request_looks_a_name_up_once_and_follows_no_redirect() {
    let server = redirecting("http://169.254.169.254/latest").await.unwrap();
    let lookup = turning([127, 0, 0, 1], [10, 0, 0, 1]);
    let policy = Policy::chosen_by_an_administrator()
        .permitting(|ip| ip.is_loopback())
        .looked_up_by(lookup.clone());
    let client = policy.client(Settings::default()).unwrap();
    let url = format!("http://a.example:{}/", server.port());

    let answer = client.request(Method::GET, &url).unwrap().send().await;
    let answer = answer.unwrap();
    let next = answer.headers()["location"].to_str().unwrap();

    assert_eq!(answer.status(), 302);
    assert_eq!(lookup.asked.load(Ordering::SeqCst), 1);
    assert_eq!(
        client.request(Method::GET, next).err(),
        Some(Refused::Inside)
    );
}
