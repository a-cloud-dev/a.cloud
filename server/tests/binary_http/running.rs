#![expect(clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::client::{Reply, Request};

pub const HOST: &str = "cloud.example.test";
pub const PASSWORD: &str = "correct horse battery";

pub struct Running {
    pub child: Child,
    pub port: u16,
    pub environment: Vec<(&'static str, String)>,
    pub log: std::path::PathBuf,
    pub cookies: Vec<(String, String)>,
    database: Option<acloud_core::testing::TestDatabase>,
}

impl Running {
    pub async fn start() -> Self {
        Self::start_with(&[]).await
    }

    pub async fn start_with(extra: &[(&'static str, String)]) -> Self {
        Self::start_as(&["serve"], extra).await
    }

    pub async fn start_as(arguments: &[&str], extra: &[(&'static str, String)]) -> Self {
        let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
        let scratch = acloud_core::testing::create_database(&base)
            .await
            .expect("fresh database");
        let port = free_port();
        let data = std::env::temp_dir().join(format!("acloud-binary-{}", laravel::str::random(12)));
        let mut environment = vec![
            ("DATABASE_URL", scratch.url.clone()),
            ("DATA_DIR", data.to_string_lossy().into_owned()),
            ("APP_URL", format!("https://{HOST}")),
            ("SERVER_HOST", "127.0.0.1".to_owned()),
            ("SERVER_PORT", port.to_string()),
            ("SWEEP_INTERVAL_SECONDS", "1".to_owned()),
            ("PATH", std::env::var("PATH").unwrap_or_default()),
        ];
        environment.extend(extra.iter().cloned());
        let child = started(arguments, &environment, &data.with_extension("log"));
        let mut running = Self {
            child,
            port,
            environment,
            log: data.with_extension("log"),
            cookies: Vec::new(),
            database: Some(scratch),
        };
        running.wait_until_ready().await;

        running
    }

    pub async fn beside(&self) -> Self {
        self.beside_with(&[]).await
    }

    pub async fn beside_with(&self, other: &[(&'static str, String)]) -> Self {
        let port = free_port();
        let mut environment = self.environment.clone();
        environment.push(("SERVER_PORT", port.to_string()));
        environment.extend(other.iter().cloned());
        let log = self.log.with_extension("second.log");
        let child = started(&["serve"], &environment, &log);
        let mut running = Self {
            child,
            port,
            environment,
            log,
            cookies: self.cookies.clone(),
            database: None,
        };
        running.wait_until_ready().await;

        running
    }

    pub async fn wait_until_ready(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline {
            if let Ok(reply) = self.exchange(Request::get("/status.php")).await
                && reply.status == 200
            {
                return;
            }
            if let Some(status) = self.child.try_wait().expect("poll the child") {
                panic!("the server exited early with {status}");
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        panic!("the server did not answer /status.php in time");
    }

    pub async fn exchange(&self, request: Request) -> std::io::Result<Reply> {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).await?;
        let cookie = self
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: same-origin\r\nConnection: close\r\nCookie: {cookie}\r\nContent-Length: {}\r\n",
            request.method,
            request.path,
            request.body.len()
        );
        for (name, value) in &request.headers {
            let _ = write!(head, "{name}: {value}\r\n");
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(&request.body).await?;
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await?;

        Ok(Reply::parse(&raw))
    }

    pub async fn send(&mut self, request: Request) -> (u16, String) {
        let reply = self.send_reply(request).await;

        (reply.status, reply.body)
    }

    pub async fn send_reply(&mut self, request: Request) -> Reply {
        let reply = self.exchange(request).await.expect("response");
        for value in &reply.cookies {
            if let Some((name, value)) = value.split(';').next().unwrap_or_default().split_once('=')
            {
                self.cookies.retain(|(known, _)| known != name);
                self.cookies.push((name.to_owned(), value.to_owned()));
            }
        }

        reply
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        drop(self.database.take());
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("free port")
        .local_addr()
        .expect("address")
        .port()
}

fn started(
    arguments: &[&str],
    environment: &[(&'static str, String)],
    log: &std::path::Path,
) -> Child {
    command(environment)
        .stderr(Stdio::from(std::fs::File::create(log).expect("log file")))
        .args(arguments)
        .spawn()
        .expect("start the binary")
}

const ALLOW_UNCONFINED: &str = "ACLOUD_ALLOW_UNCONFINED";

pub fn command(environment: &[(&'static str, String)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_acloud"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_clear()
        .envs(
            environment
                .iter()
                .map(|(name, value)| (*name, value.as_str())),
        )
        .envs(std::env::var_os(ALLOW_UNCONFINED).map(|value| (ALLOW_UNCONFINED, value)))
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    command
}

pub fn basic(login: &str, secret: &str) -> String {
    crate::support::basic(login, secret)
}
