use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sqlx::postgres::PgConnectOptions;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener, UnixStream};
use tokio::task::{JoinHandle, JoinSet};

use crate::secret::random_token;

const CHUNK: usize = 16 * 1024;
const NAME_LENGTH: usize = 12;

#[derive(Debug, Clone)]
enum Upstream {
    Tcp(String, u16),
    Unix(PathBuf),
}

impl Upstream {
    fn of(options: &PgConnectOptions) -> Self {
        let port = options.get_port();
        let file = format!(".s.PGSQL.{port}");
        match options.get_socket() {
            Some(directory) => Self::Unix(directory.join(file)),
            None if options.get_host().starts_with('/') => {
                Self::Unix(PathBuf::from(options.get_host()).join(file))
            }
            None => Self::Tcp(options.get_host().to_owned(), port),
        }
    }
}

#[derive(Debug)]
pub(super) struct Bounded {
    directory: PathBuf,
    trips: Arc<AtomicUsize>,
    accepting: JoinHandle<()>,
}

impl Bounded {
    pub(super) fn start(
        options: PgConnectOptions,
        limit: usize,
    ) -> std::io::Result<(Self, PgConnectOptions)> {
        let name = format!("acl-{}", random_token(NAME_LENGTH));
        let directory = std::env::temp_dir().join(name);
        DirBuilder::new().mode(0o700).create(&directory)?;
        let port = options.get_port();
        let listener = UnixListener::bind(directory.join(format!(".s.PGSQL.{port}")))?;
        let trips = Arc::new(AtomicUsize::new(0));
        let accepting = tokio::spawn(accept(
            listener,
            Upstream::of(&options),
            limit,
            trips.clone(),
        ));
        let through = options.socket(&directory);
        Ok((
            Self {
                directory,
                trips,
                accepting,
            },
            through,
        ))
    }

    pub(super) fn trips(&self) -> usize {
        self.trips.load(Ordering::SeqCst)
    }
}

impl Drop for Bounded {
    fn drop(&mut self) {
        self.accepting.abort();
        if let Err(error) = std::fs::remove_dir_all(&self.directory) {
            tracing::warn!(%error, "a database relay directory remains");
        }
    }
}

async fn accept(listener: UnixListener, upstream: Upstream, limit: usize, trips: Arc<AtomicUsize>) {
    let mut relays = JoinSet::new();
    loop {
        match listener.accept().await {
            Ok((client, _)) => {
                relays.spawn(relay(client, upstream.clone(), limit, trips.clone()));
            }
            Err(error) => {
                tracing::error!(%error, "the database relay stopped accepting");
                return;
            }
        }
        while relays.try_join_next().is_some() {}
    }
}

async fn relay(client: UnixStream, upstream: Upstream, limit: usize, trips: Arc<AtomicUsize>) {
    if let Err(error) = connect(client, upstream, limit, &trips).await {
        tracing::debug!(%error, "a relayed database connection ended");
    }
}

async fn connect(
    client: UnixStream,
    upstream: Upstream,
    limit: usize,
    trips: &AtomicUsize,
) -> std::io::Result<()> {
    match upstream {
        Upstream::Tcp(host, port) => {
            let server = TcpStream::connect((host.as_str(), port)).await?;
            server.set_nodelay(true)?;
            copy(client, server, limit, trips).await
        }
        Upstream::Unix(path) => {
            let server = UnixStream::connect(path).await?;
            copy(client, server, limit, trips).await
        }
    }
}

async fn copy(
    client: UnixStream,
    server: impl AsyncRead + AsyncWrite + Send,
    limit: usize,
    trips: &AtomicUsize,
) -> std::io::Result<()> {
    let (client_reads, client_writes) = client.into_split();
    let (server_reads, server_writes) = tokio::io::split(server);
    let received = AtomicUsize::new(0);
    tokio::select! {
        outcome = send(client_reads, server_writes, &received) => outcome,
        outcome = receive(server_reads, client_writes, &received, limit) => {
            if outcome? {
                trips.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        }
    }
}

async fn send(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    received: &AtomicUsize,
) -> std::io::Result<()> {
    let mut chunk = [0u8; CHUNK];
    loop {
        let read = from.read(&mut chunk).await?;
        if read == 0 {
            return Ok(());
        }
        received.store(0, Ordering::SeqCst);
        to.write_all(&chunk[..read]).await?;
    }
}

async fn receive(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    received: &AtomicUsize,
    limit: usize,
) -> std::io::Result<bool> {
    let mut chunk = [0u8; CHUNK];
    loop {
        let read = from.read(&mut chunk).await?;
        if read == 0 {
            return Ok(false);
        }
        if received.fetch_add(read, Ordering::SeqCst) + read > limit {
            return Ok(true);
        }
        to.write_all(&chunk[..read]).await?;
    }
}
