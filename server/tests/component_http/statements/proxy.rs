use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_core::testing::statements::{
    CHECK_AFTER_A_RELEASE, OPENING_OF_A_BRIEF_TRANSACTION, RENEWAL_OF_A_LEASE,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};

const QUIET: Duration = Duration::from_millis(400);
const PATIENCE: Duration = Duration::from_secs(30);
const KEPT_HALF_A_MINUTE: &[u8] = b"ai.settings";

#[derive(Clone)]
pub struct Statement {
    pub role: String,
    pub text: String,
}

#[derive(Default)]
struct Seen {
    statements: Vec<Statement>,
    last: Option<Instant>,
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Seen>>);

impl Log {
    fn seen<T>(&self, with: impl FnOnce(&mut Seen) -> T) -> T {
        with(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn add(&self, role: &str, text: &str) {
        self.seen(|seen| {
            seen.last = Some(Instant::now());
            seen.statements.push(Statement {
                role: role.to_owned(),
                text: text.to_owned(),
            });
        });
    }
}

pub struct Proxy {
    address: String,
    log: Log,
    accepting: tokio::task::JoinHandle<()>,
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

impl Proxy {
    pub async fn before(url: &str) -> (Self, String) {
        let (head, rest) = url.split_once('@').expect("a user in the database address");
        let (server, database) = rest.split_once('/').expect("a database in the address");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address").to_string();
        let log = Log::default();
        let accepting = tokio::spawn(accept(listener, server.to_owned(), log.clone()));
        let through = format!("{head}@{address}/{database}?sslmode=disable");
        let proxy = Self {
            address,
            log,
            accepting,
        };
        (proxy, through)
    }

    pub async fn quiet(&self) {
        let started = Instant::now();
        loop {
            tokio::time::sleep(QUIET / 4).await;
            let last = self.log.seen(|seen| seen.last);
            if last.is_none_or(|last| last.elapsed() >= QUIET) {
                return;
            }
            assert!(
                started.elapsed() < PATIENCE,
                "the database behind {} never becomes quiet: {:?}",
                self.address,
                self.log
                    .seen(|seen| seen.statements.last().map(|one| one.text.clone())),
            );
        }
    }

    pub fn take(&self) -> Vec<Statement> {
        self.log.seen(|seen| std::mem::take(&mut seen.statements))
    }
}

async fn accept(listener: TcpListener, server: String, log: Log) {
    while let Ok((client, _)) = listener.accept().await {
        let Ok(upstream) = TcpStream::connect(&server).await else {
            return;
        };
        if client.set_nodelay(true).is_err() || upstream.set_nodelay(true).is_err() {
            return;
        }
        let (from_client, to_client) = client.into_split();
        let (mut from_server, to_server) = upstream.into_split();
        let mut back = to_client;
        tokio::spawn(async move {
            let _ = tokio::io::copy(&mut from_server, &mut back).await;
        });
        let log = log.clone();
        tokio::spawn(async move {
            let _ = relay(from_client, to_server, log).await;
        });
    }
}

struct Portal {
    statement: String,
    is_by_the_clock: bool,
}

#[derive(Default)]
struct Session {
    role: String,
    prepared: HashMap<String, String>,
    portals: HashMap<String, Portal>,
    is_after_the_clock: bool,
    opened: Option<String>,
    is_renewing: bool,
}

async fn relay(mut from: OwnedReadHalf, mut to: OwnedWriteHalf, log: Log) -> std::io::Result<()> {
    let length = from.read_i32().await?;
    let startup = body(&mut from, length).await?;
    to.write_i32(length).await?;
    to.write_all(&startup).await?;
    let mut session = Session {
        role: role_of(&startup),
        ..Session::default()
    };
    loop {
        let kind = from.read_u8().await?;
        let length = from.read_i32().await?;
        let message = body(&mut from, length).await?;
        session.read(kind, &message, &log);
        let mut whole = Vec::with_capacity(message.len() + 5);
        whole.push(kind);
        whole.extend_from_slice(&length.to_be_bytes());
        whole.extend_from_slice(&message);
        to.write_all(&whole).await?;
    }
}

async fn body(from: &mut OwnedReadHalf, length: i32) -> std::io::Result<Vec<u8>> {
    let length = usize::try_from(length).unwrap_or_default();
    let mut body = vec![0; length.saturating_sub(4)];
    from.read_exact(&mut body).await?;
    Ok(body)
}

fn strings(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes
        .split(|byte| *byte == 0)
        .map(|part| String::from_utf8_lossy(part).into_owned())
}

fn role_of(startup: &[u8]) -> String {
    let mut parts = strings(startup.get(4..).unwrap_or_default());
    while let Some(name) = parts.next() {
        let value = parts.next().unwrap_or_default();
        if name == "user" {
            return value;
        }
    }
    String::new()
}

impl Session {
    fn read(&mut self, kind: u8, message: &[u8], log: &Log) {
        let mut parts = strings(message);
        let first = parts.next().unwrap_or_default();
        match kind {
            b'Q' => self.ran(&first, false, log),
            b'P' => {
                self.prepared
                    .insert(first, parts.next().unwrap_or_default());
            }
            b'B' => self.bind(first, parts.next().unwrap_or_default(), message),
            b'E' => self.execute(&first, log),
            _ => {}
        }
    }

    fn bind(&mut self, portal: String, statement: String, message: &[u8]) {
        let is_by_the_clock = message
            .windows(KEPT_HALF_A_MINUTE.len())
            .any(|part| part == KEPT_HALF_A_MINUTE);
        self.portals.insert(
            portal,
            Portal {
                statement,
                is_by_the_clock,
            },
        );
    }

    fn execute(&mut self, portal: &str, log: &Log) {
        let bound = self.portals.get(portal);
        let is_by_the_clock = bound.is_some_and(|portal| portal.is_by_the_clock);
        let text = bound.and_then(|portal| self.prepared.get(&portal.statement));
        let text = text.map_or("unknown statement", String::as_str).to_owned();
        self.ran(&text, is_by_the_clock, log);
    }

    fn ran(&mut self, text: &str, is_by_the_clock: bool, log: &Log) {
        if text.starts_with(OPENING_OF_A_BRIEF_TRANSACTION) {
            self.opened = Some(text.to_owned());
            return;
        }
        if let Some(opened) = self.opened.take() {
            self.is_renewing = text.contains(RENEWAL_OF_A_LEASE);
            if !self.is_renewing {
                log.add(&self.role, &opened);
            }
        }
        if self.is_renewing {
            let is_over = text == "COMMIT" || text == "ROLLBACK";
            self.is_renewing = !is_over;
            self.is_after_the_clock = is_over;
            return;
        }
        let is_its_check = self.is_after_the_clock && text == CHECK_AFTER_A_RELEASE;
        self.is_after_the_clock = is_by_the_clock || text.contains(RENEWAL_OF_A_LEASE);
        if !self.is_after_the_clock && !is_its_check {
            log.add(&self.role, text);
        }
    }
}
