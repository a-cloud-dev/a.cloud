use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};

use crate::Result;

#[derive(Default)]
struct Shared {
    awaited: Mutex<Option<&'static str>>,
    seen: Notify,
    released: watch::Sender<u64>,
}

pub struct Stalling {
    pub url: String,
    shared: Arc<Shared>,
}

impl Stalling {
    pub async fn start(database_url: &str) -> Result<Self> {
        let parts = database_url.split_once('@').and_then(|(head, tail)| {
            let (server, database) = tail.split_once('/')?;
            Some((head, server.to_owned(), database))
        });
        let Some((head, server, database)) = parts else {
            return Err(sqlx::Error::Configuration("not a database address".into()).into());
        };
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared::default());
        let url = format!("{head}@127.0.0.1:{port}/{database}");
        tokio::spawn(accept(listener, server, Arc::clone(&shared)));
        Ok(Self { url, shared })
    }

    pub fn hold_answer_to(&self, statement: &'static str) {
        *locked(&self.shared.awaited) = Some(statement);
    }

    pub async fn held(&self) {
        self.shared.seen.notified().await;
    }

    pub fn release(&self) {
        *locked(&self.shared.awaited) = None;
        self.shared.released.send_modify(|count| *count += 1);
    }
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

async fn accept(listener: TcpListener, server: String, shared: Arc<Shared>) {
    while let Ok((client, _)) = listener.accept().await {
        let Ok(upstream) = TcpStream::connect(&server).await else {
            continue;
        };
        let (client_reads, client_writes) = client.into_split();
        let (server_reads, server_writes) = upstream.into_split();
        let (hold, held) = watch::channel(None);
        tokio::spawn(asking(
            client_reads,
            server_writes,
            hold,
            Arc::clone(&shared),
        ));
        tokio::spawn(answering(
            server_reads,
            client_writes,
            held,
            Arc::clone(&shared),
        ));
    }
}

async fn asking(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    hold: watch::Sender<Option<u64>>,
    shared: Arc<Shared>,
) {
    let mut bytes = vec![0; 64 * 1024];
    while let Ok(length @ 1..) = from.read(&mut bytes).await {
        let sent = &bytes[..length];
        let is_awaited = locked(&shared.awaited)
            .take_if(|statement| is_query(sent, statement))
            .is_some();
        if is_awaited {
            hold.send_replace(Some(*shared.released.borrow()));
            shared.seen.notify_one();
        }
        if to.write_all(sent).await.is_err() {
            break;
        }
    }
}

fn is_query(sent: &[u8], statement: &str) -> bool {
    let needle = [statement.as_bytes(), &[0]].concat();
    sent.first() == Some(&b'Q') && sent.windows(needle.len()).any(|part| part == needle)
}

async fn answering(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    held: watch::Receiver<Option<u64>>,
    shared: Arc<Shared>,
) {
    let mut released = shared.released.subscribe();
    let mut bytes = vec![0; 64 * 1024];
    while let Ok(length @ 1..) = from.read(&mut bytes).await {
        let since = *held.borrow();
        if let Some(since) = since
            && released.wait_for(|count| *count > since).await.is_err()
        {
            break;
        }
        if to.write_all(&bytes[..length]).await.is_err() {
            break;
        }
    }
}
