use std::sync::{Arc, Mutex};

use acloud_core::Cloud;
use acloud_mail::Relay;
use app::services::relay_of;
use laravel::testing::prelude::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

use super::{PAGE, SECRET, form};
use crate::support;

type Log = Arc<Mutex<Vec<String>>>;

pub(super) struct MailServer {
    pub(super) port: u16,
    certificate: CertificateDer<'static>,
    log: Log,
}

fn answer(command: &str, encrypted: bool, offers_tls: bool) -> &'static [u8] {
    let verb = command.to_ascii_uppercase();
    if verb.starts_with("EHLO") {
        return match (encrypted, offers_tls) {
            (false, true) => b"250-test\r\n250 STARTTLS\r\n",
            _ => b"250-test\r\n250 AUTH PLAIN\r\n",
        };
    }
    if !encrypted && !verb.starts_with("QUIT") {
        return b"530 5.7.0 STARTTLS first\r\n";
    }
    if verb.starts_with("AUTH PLAIN ") {
        return b"235 2.7.0 accepted\r\n";
    }
    if verb.starts_with("RCPT TO:<GONE@") {
        return b"550 5.1.1 nobody here\r\n";
    }
    if verb.starts_with("RCPT TO:<BUSY@") {
        return b"451 4.2.0 later\r\n";
    }
    match verb.as_str() {
        "DATA" => b"354 go on\r\n",
        "QUIT" => b"221 bye\r\n",
        _ => b"250 2.0.0 ok\r\n",
    }
}

async fn converse<S>(stream: S, log: &Log, encrypted: bool, offers_tls: bool) -> Option<S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut lines = BufReader::new(stream);
    let mut in_message = false;
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).await.unwrap_or(0) == 0 {
            return None;
        }
        let command = line.trim_end_matches("\r\n").to_owned();
        let channel = if encrypted { "tls" } else { "open" };
        log.lock()
            .expect("log")
            .push(format!("{channel} {command}"));
        if in_message && command != "." {
            continue;
        }
        in_message = command == "DATA";
        if offers_tls && !encrypted && command == "STARTTLS" {
            let stream = lines.get_mut();
            stream.write_all(b"220 ready\r\n").await.ok()?;
            return Some(lines.into_inner());
        }
        let reply = answer(&command, encrypted, offers_tls);
        lines.get_mut().write_all(reply).await.ok()?;
    }
}

async fn serve(mut stream: TcpStream, acceptor: TlsAcceptor, offers_tls: bool, log: Log) {
    if stream.write_all(b"220 test ready\r\n").await.is_err() {
        return;
    }
    let Some(stream) = converse(stream, &log, false, offers_tls).await else {
        return;
    };
    if let Ok(secure) = acceptor.accept(stream).await {
        converse(secure, &log, true, offers_tls).await;
    }
}

pub(super) async fn mail_server(offers_tls: bool) -> MailServer {
    let generated =
        rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).expect("certificate");
    let certificate = generated.cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(generated.signing_key.serialize_der().into());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key)
        .expect("server config");
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listen");
    let port = listener.local_addr().expect("address").port();
    let log = Log::default();
    let shared = log.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(serve(stream, acceptor.clone(), offers_tls, shared.clone()));
        }
    });
    MailServer {
        port,
        certificate,
        log,
    }
}

impl MailServer {
    pub(super) fn seen(&self) -> Vec<String> {
        self.log.lock().expect("log").clone()
    }

    pub(super) async fn is_set_up(&self, app: &Application) -> Relay {
        let admin = support::member(app, "root", true).await;
        app.put(PAGE)
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .json(form("localhost", self.port, "relay-user", Some(SECRET)))
            .await
            .assert_redirect();
        let cloud = app.resolve::<Cloud>().await;
        relay_of(&cloud, "https://cloud.example.org").trusting(self.certificate.clone())
    }
}
