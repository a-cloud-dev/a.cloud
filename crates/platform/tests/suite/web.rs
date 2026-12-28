use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use acloud_outbound::Lookup;
use acloud_platform::Outbound;
use async_trait::async_trait;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

use crate::harness::HOSTS;

pub const OWN: &str = "tracker.example.test";
pub const LOCAL: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
pub const PRIVATE: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));

const MOST_HELD: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Names(Mutex<HashMap<String, Vec<Vec<IpAddr>>>>);

impl Names {
    pub fn answer(&self, host: &str, answers: &[&[IpAddr]]) {
        let answers = answers.iter().rev().map(|one| one.to_vec()).collect();
        self.0.lock().unwrap().insert(host.to_owned(), answers);
    }
}

#[async_trait]
impl Lookup for Names {
    async fn lookup(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        let mut names = self.0.lock().unwrap();
        let Some(answers) = names.get_mut(host) else {
            return Ok(vec![LOCAL]);
        };
        if answers.len() > 1 {
            Ok(answers.pop().unwrap_or_default())
        } else {
            Ok(answers.last().cloned().unwrap_or_default())
        }
    }
}

#[derive(Clone)]
pub struct Seen {
    pub head: String,
    pub body: String,
}

pub struct Web {
    pub port: u16,
    pub names: Arc<Names>,
    root: Vec<u8>,
    seen: Arc<Mutex<Vec<Seen>>>,
    dropped: Arc<AtomicUsize>,
}

fn only_local(address: IpAddr) -> bool {
    address == LOCAL
}

impl Web {
    pub async fn start() -> Self {
        let names = HOSTS.iter().chain([&OWN]).map(|host| (*host).to_owned());
        let certified = rcgen::generate_simple_self_signed(names.collect::<Vec<_>>()).unwrap();
        let root = certified.cert.der().to_vec();
        let key = PrivateKeyDer::try_from(certified.signing_key.serialize_der()).unwrap();
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from(root.clone())], key)
            .unwrap();
        let listener = TcpListener::bind((LOCAL, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let dropped: Arc<AtomicUsize> = Arc::default();
        tokio::spawn(accept(listener, acceptor, seen.clone(), dropped.clone()));
        Self {
            dropped,
            port,
            names: Arc::default(),
            root,
            seen,
        }
    }

    pub fn outbound(&self) -> Outbound {
        Outbound {
            lookup: self.names.clone(),
            permits: only_local,
            permits_inside: only_local,
            trusted_roots: vec![self.root.clone()],
            port: self.port,
            max_inline: 1000,
            max_response: 4000,
            ..Outbound::default()
        }
    }

    pub fn url(&self, host: &str, path: &str) -> String {
        format!("https://{host}:{}{path}", self.port)
    }

    pub fn dropped(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

async fn accept(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    seen: Arc<Mutex<Vec<Seen>>>,
    dropped: Arc<AtomicUsize>,
) {
    while let Ok((stream, _)) = listener.accept().await {
        let (acceptor, seen, dropped) = (acceptor.clone(), seen.clone(), dropped.clone());
        tokio::spawn(async move {
            if let Ok(stream) = acceptor.accept(stream).await {
                serve(stream, seen, dropped).await;
            }
        });
    }
}

async fn read(stream: &mut TlsStream<TcpStream>) -> Option<Seen> {
    let mut received = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let count = stream.read(&mut chunk).await.ok()?;
        if count == 0 {
            return None;
        }
        received.extend_from_slice(&chunk[..count]);
        let text = String::from_utf8_lossy(&received);
        let Some((head, body)) = text.split_once("\r\n\r\n") else {
            continue;
        };
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or_default();
        if body.len() >= length {
            return Some(Seen {
                head: head.to_owned(),
                body: body.to_owned(),
            });
        }
    }
}

fn answered(status: &str, extra: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{extra}connection: close\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
}

async fn stay(mut stream: TlsStream<TcpStream>, dropped: &AtomicUsize) {
    let answer = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello";
    let _ = stream.write_all(answer.as_bytes()).await;
    let _ = stream.flush().await;
    let mut rest = [0u8; 4096];
    while stream.read(&mut rest).await.is_ok_and(|count| count > 0) {}
    dropped.fetch_add(1, Ordering::SeqCst);
}

async fn again(mut stream: TlsStream<TcpStream>, first: Seen, seen: Arc<Mutex<Vec<Seen>>>) {
    let mut request = Some(first);
    while let Some(asked) = request {
        seen.lock().unwrap().push(asked);
        let answer = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhello";
        let _ = stream.write_all(answer.as_bytes()).await;
        let _ = stream.flush().await;
        request = read(&mut stream).await;
    }
}

async fn drip(mut stream: TlsStream<TcpStream>) {
    let head = "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: 8\r\n\r\nfirs";
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.flush().await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    let _ = stream.write_all(b"last").await;
    let _ = stream.shutdown().await;
}

async fn another_ended(dropped: &AtomicUsize) {
    while dropped.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn held(mut stream: TlsStream<TcpStream>, dropped: &AtomicUsize) {
    let head = "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: 2001\r\n\r\n";
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(&[b'x'; 2000]).await;
    let _ = stream.flush().await;
    let mut rest = [0u8; 1];
    tokio::select! {
        _ = stream.read(&mut rest) => {
            dropped.fetch_add(1, Ordering::SeqCst);
            return;
        }
        () = another_ended(dropped) => {}
        () = tokio::time::sleep(MOST_HELD) => {}
    }
    let _ = stream.write_all(b"x").await;
    let _ = stream.shutdown().await;
}

async fn serve(
    mut stream: TlsStream<TcpStream>,
    seen: Arc<Mutex<Vec<Seen>>>,
    dropped: Arc<AtomicUsize>,
) {
    let Some(request) = read(&mut stream).await else {
        return;
    };
    let target = request
        .head
        .split(' ')
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    if target == "/again" {
        again(stream, request, seen).await;
        dropped.fetch_add(1, Ordering::SeqCst);
        return;
    }
    seen.lock().unwrap().push(request);
    match target.as_str() {
        "/stay" => return stay(stream, &dropped).await,
        "/drip" => return drip(stream).await,
        "/held" => return held(stream, &dropped).await,
        _ => {}
    }
    let answer = match target.split_once('?') {
        Some(("/redirect", to)) => answered("302 Found", &format!("location: {to}\r\n"), ""),
        Some(("/keep", to)) => answered("307 Again", &format!("location: {to}\r\n"), ""),
        _ if target == "/big" => answered("200 OK", "", &"x".repeat(2000)),
        _ if target == "/huge" => answered("200 OK", "", &"x".repeat(5000)),
        _ if target == "/slow" => {
            tokio::time::sleep(Duration::from_secs(5)).await;
            answered("200 OK", "", "late")
        }
        _ => answered("200 OK", "", "hello"),
    };
    let _ = stream.write_all(answer.as_bytes()).await;
    let _ = stream.shutdown().await;
}
