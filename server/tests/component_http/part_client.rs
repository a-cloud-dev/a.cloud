use std::path::PathBuf;
use std::time::Duration;

use laravel::Application;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use crate::component_http::fixtures::Fixture;
use crate::component_http::part_tls::accepting_any_certificate;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;
use crate::free_ports::free_port;

pub const SCANNER: &str = "scanner";
pub const PATIENCE: Duration = Duration::from_secs(90);
pub const WITHDRAWN: Duration = Duration::from_secs(4);
pub const FIRST: &str = "127.0.0.1";
pub const SECOND: &str = "::1";
pub const SCOPES: &str = "\"acloud:platform/sql\", \"acloud:platform/identity\", \
    \"acloud:platform/live\", \"acloud:platform/secrets\"";
const LOOK: Duration = Duration::from_millis(50);
pub const SCHEMA: &[u8] = include_bytes!("../fixtures/components/sql/0001_notes.sql");

trait Wire: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Wire for T {}

pub struct Client(BufReader<Box<dyn Wire>>);

impl Client {
    pub async fn plain(host: &str, port: u16) -> Option<Self> {
        let stream = TcpStream::connect((host, port)).await.ok()?;
        Self(BufReader::new(Box::new(stream))).introduced().await
    }

    pub async fn secure(host: &str, port: u16) -> Option<Self> {
        Self::unasked(host, port).await?.introduced().await
    }

    pub async fn unasked(host: &str, port: u16) -> Option<Self> {
        let stream = TcpStream::connect((host, port)).await.ok()?;
        let name = "localhost".try_into().expect("a name");
        let connector = accepting_any_certificate();
        let wire = connector.connect(name, stream).await.ok()?;
        Some(Self(BufReader::new(Box::new(wire))))
    }

    async fn introduced(mut self) -> Option<Self> {
        let hello = self.hear().await?;
        assert!(hello.starts_with("hello "), "{hello}");
        Some(self)
    }

    pub async fn say(&mut self, line: &str) {
        let line = format!("{line}\n");
        self.0.write_all(line.as_bytes()).await.expect("write");
        self.0.flush().await.expect("flush");
    }

    pub async fn hear(&mut self) -> Option<String> {
        let mut line = String::new();
        let read = tokio::time::timeout(PATIENCE, self.0.read_line(&mut line))
            .await
            .expect("an answer in time");
        matches!(read, Ok(length) if length > 0).then(|| line.trim_end().to_owned())
    }

    pub async fn ask(&mut self, line: &str) -> String {
        self.say(line).await;
        self.hear().await.expect("an open connection")
    }

    pub async fn is_closed_within(&mut self, patience: Duration) -> bool {
        tokio::time::timeout(patience, self.hear())
            .await
            .is_ok_and(|heard| heard.is_none())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Certified {
    Never,
    Later,
    Now,
}

pub struct Site {
    pub world: World,
    pub shelf: Shelf,
    pub port: u16,
    pub encryption: &'static str,
    more: &'static str,
    files: TempDir,
}

pub fn section(port: u16, encryption: &str) -> &'static str {
    format!("[[ports]]\nname = \"talk\"\nport = {port}\nencryption = \"{encryption}\"\n").leak()
}

fn certificate_paths(files: &TempDir) -> [PathBuf; 2] {
    ["cert.pem", "key.pem"].map(|name| files.path().join(name))
}

pub fn certified(files: &TempDir) -> [PathBuf; 2] {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).expect("made");
    let paths = certificate_paths(files);
    std::fs::write(&paths[0], made.cert.pem()).expect("certificate");
    std::fs::write(&paths[1], made.signing_key.serialize_pem()).expect("key");
    paths
}

impl Site {
    pub async fn open(encryption: &'static str) -> Self {
        Self::hosted(encryption, true).await
    }

    pub async fn reaching(more: &'static str) -> Self {
        Self::built("none", Certified::Now, more).await
    }

    pub async fn waiting_for_its_certificate() -> Self {
        Self::built("always", Certified::Later, "").await
    }

    pub async fn hosted(encryption: &'static str, has_certificate: bool) -> Self {
        let certified = if has_certificate {
            Certified::Now
        } else {
            Certified::Never
        };
        Self::built(encryption, certified, "").await
    }

    async fn built(encryption: &'static str, when: Certified, more: &'static str) -> Self {
        let files = TempDir::new().expect("folder");
        let paths = if when == Certified::Now {
            certified(&files)
        } else {
            certificate_paths(&files)
        };
        let mut envs = vec![("PLUGIN_PORTS_HOST", FIRST)];
        if when != Certified::Never {
            envs.push(("PLUGIN_TLS_CERT", paths[0].to_str().expect("path")));
            envs.push(("PLUGIN_TLS_KEY", paths[1].to_str().expect("path")));
        }
        let site = Self {
            world: World::configured(&envs).await,
            shelf: Shelf::open().await,
            port: free_port(),
            encryption,
            more,
            files,
        };
        site.shelf
            .publish(&[site.release("1.0.0", Fixture::Scanner)]);
        site.world.subscribe(&site.shelf).await;
        site.world.take_offer(SCANNER).await;
        app::testing::keep_plugin_parts(&site.world.app).await;
        site
    }

    pub fn certify(&self) {
        certified(&self.files);
    }

    pub fn release(&self, version: &'static str, fixture: Fixture) -> Release {
        let mut made = release(SCANNER, version, fixture);
        made.scopes = SCOPES;
        made.sections = self.sections(self.more);
        made.assets
            .push(("migrations/0001_notes.sql", SCHEMA.to_vec()));
        made
    }

    pub fn sections(&self, more: &str) -> &'static str {
        format!("{}{more}", section(self.port, self.encryption)).leak()
    }

    pub async fn second_node(&self) -> Application {
        self.second_node_with(&[]).await
    }

    pub async fn second_node_with(&self, more: &[(&str, &str)]) -> Application {
        let paths = certificate_paths(&self.files);
        let own = [
            ("PLUGIN_PORTS_HOST", SECOND),
            ("PLUGIN_TLS_CERT", paths[0].to_str().expect("path")),
            ("PLUGIN_TLS_KEY", paths[1].to_str().expect("path")),
        ];
        let envs: Vec<(&str, &str)> = own.into_iter().chain(more.iter().copied()).collect();
        let node = self.world.database.node(&envs).await;
        app::testing::keep_plugin_parts(&node).await;
        node
    }

    pub async fn connect(&self, host: &str) -> Client {
        let opened = async {
            loop {
                let found = match self.encryption {
                    "always" => Client::secure(host, self.port).await,
                    _ => Client::plain(host, self.port).await,
                };
                if let Some(client) = found {
                    return client;
                }
                tokio::time::sleep(LOOK).await;
            }
        };
        let client = tokio::time::timeout(PATIENCE, opened).await.ok();
        assert!(client.is_some(), "it stays shut: {}", self.health().await);
        client.expect("the port opens")
    }

    pub async fn shuts_within(&self, host: &str, patience: Duration) -> bool {
        tokio::time::timeout(patience, async {
            while !self.is_shut(host).await {
                tokio::time::sleep(LOOK).await;
            }
        })
        .await
        .is_ok()
    }

    pub async fn is_shut(&self, host: &str) -> bool {
        TcpStream::connect((host, self.port)).await.is_err()
    }

    pub async fn send(&self, method: &str, path: &str, body: Value) {
        let (status, body) = self.world.admin_send(method, path, body).await;
        assert!(matches!(status, 200 | 302), "{status} {body}");
    }

    pub async fn switch(&self, is_on: bool) {
        let path = format!("/admin/apps/{SCANNER}/enabled");
        self.send("PUT", &path, json!({ "enabled": is_on })).await;
    }

    pub async fn health(&self) -> Value {
        self.health_check("connections").await
    }

    pub async fn health_check(&self, id: &str) -> Value {
        let checks = self
            .world
            .page("/admin/health", "admin/Health", "checks")
            .await;
        checks
            .as_array()
            .expect("checks")
            .iter()
            .find(|check| check["id"] == id)
            .cloned()
            .unwrap_or_default()
    }

    pub async fn health_until(&self, status: &str) -> Value {
        self.check_until("connections", status).await
    }

    pub async fn check_until(&self, id: &str, status: &str) -> Value {
        let found = async {
            loop {
                let check = self.health_check(id).await;
                if check["status"] == status {
                    return check;
                }
                tokio::time::sleep(LOOK).await;
            }
        };
        tokio::time::timeout(PATIENCE, found)
            .await
            .expect("the health page says so")
    }
}
