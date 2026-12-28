use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

const BLOCK: usize = 64 * 1024;

pub struct Encrypted {
    pub endpoint: String,
    pub certificate: String,
}

pub async fn encrypted(store: &str) -> anyhow::Result<Encrypted> {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()])?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let settings = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key)?;
    let acceptor = TlsAcceptor::from(Arc::new(settings));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("https://localhost:{}", listener.local_addr()?.port());
    let store = address(store);
    tokio::spawn(async move {
        while let Ok((visitor, _)) = listener.accept().await {
            let (acceptor, store) = (acceptor.clone(), store.clone());
            tokio::spawn(async move {
                let mut visitor = acceptor.accept(visitor).await?;
                let mut store = TcpStream::connect(store).await?;
                tokio::io::copy_bidirectional(&mut visitor, &mut store).await
            });
        }
    });
    Ok(Encrypted {
        endpoint,
        certificate: made.cert.pem(),
    })
}

#[derive(Clone)]
pub struct Loss {
    marker: &'static [u8],
    is_asked: Arc<AtomicBool>,
    is_lost: Arc<AtomicBool>,
}

impl Loss {
    pub fn happened(&self) -> bool {
        self.is_lost.load(Ordering::Acquire)
    }
}

pub async fn losing_one_answer(
    store: &str,
    marker: &'static str,
) -> anyhow::Result<(String, Loss)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://localhost:{}", listener.local_addr()?.port());
    let loss = Loss {
        marker: marker.as_bytes(),
        is_asked: Arc::default(),
        is_lost: Arc::default(),
    };
    let (store, shared) = (address(store), loss.clone());
    tokio::spawn(async move {
        while let Ok((visitor, _)) = listener.accept().await {
            let (store, loss) = (store.clone(), shared.clone());
            tokio::spawn(async move {
                let (from_visitor, to_visitor) = visitor.into_split();
                let (from_store, to_store) = TcpStream::connect(store).await?.into_split();
                tokio::try_join!(
                    questions(from_visitor, to_store, loss.clone()),
                    answers(from_store, to_visitor, loss)
                )
            });
        }
    });
    Ok((endpoint, loss))
}

async fn questions(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    loss: Loss,
) -> std::io::Result<()> {
    let mut block = vec![0; BLOCK];
    loop {
        let read = from.read(&mut block).await?;
        if read == 0 {
            return to.shutdown().await;
        }
        let mut windows = block[..read].windows(loss.marker.len());
        if !loss.happened() && windows.any(|part| part == loss.marker) {
            loss.is_asked.store(true, Ordering::Release);
        }
        to.write_all(&block[..read]).await?;
    }
}

async fn answers(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    loss: Loss,
) -> std::io::Result<()> {
    let mut block = vec![0; BLOCK];
    loop {
        let read = from.read(&mut block).await?;
        if read == 0 {
            return to.shutdown().await;
        }
        if loss.is_asked.swap(false, Ordering::AcqRel) {
            loss.is_lost.store(true, Ordering::Release);
            return Err(std::io::Error::other("the answer is lost"));
        }
        to.write_all(&block[..read]).await?;
    }
}

fn address(endpoint: &str) -> String {
    endpoint
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}
