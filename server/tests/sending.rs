#![expect(clippy::expect_used)]

use crate::support;
use std::sync::{Arc, Mutex};

use acloud_core::Cloud;
use acloud_core::testing::aging;
use app::services::Relay;
use app::support::Account;
use laravel::testing::prelude::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

const SECRET: &str = "smtp-secret-value";
const PAGE: &str = "/admin/sending";
const PROBE: &str = "/admin/sending/test";

type Log = Arc<Mutex<Vec<String>>>;

struct MailServer {
    port: u16,
    certificate: CertificateDer<'static>,
    log: Log,
}

fn form(host: &str, port: u16, username: &str, password: Option<&str>) -> Value {
    json!({"host": host, "port": port, "username": username, "password": password, "sender": "cloud@example.org"})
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

async fn mail_server(offers_tls: bool) -> MailServer {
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
    fn seen(&self) -> Vec<String> {
        self.log.lock().expect("log").clone()
    }

    async fn is_set_up(&self, app: &Application) -> Relay {
        let admin = support::member(app, "root", true).await;
        app.put(PAGE)
            .acting_as(&admin)
            .json(form("localhost", self.port, "relay-user", Some(SECRET)))
            .await
            .assert_redirect();
        let cloud = app.resolve::<Cloud>().await;
        Relay::new((*cloud).clone(), "https://cloud.example.org").trusting(self.certificate.clone())
    }
}

async fn save(app: &Application, admin: &Account, form: Value) {
    app.put(PAGE)
        .acting_as(admin)
        .from(PAGE)
        .json(form)
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test(app = support::app)]
async fn only_administrators_reach_the_mail_server(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    app.get(PAGE).acting_as(&alice).await.assert_forbidden();
    app.put(PAGE)
        .acting_as(&alice)
        .json(form("relay.example.org", 587, "", None))
        .await
        .assert_forbidden();
    app.post(PROBE)
        .acting_as(&alice)
        .json(json!({"to": "ann@example.org"}))
        .await
        .assert_forbidden();
    app.delete(PAGE).acting_as(&alice).await.assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn the_password_is_stored_sealed_never_shown_and_kept_for_the_same_login(app: Application) {
    let admin = support::member(&app, "root", true).await;
    save(
        &app,
        &admin,
        form("SMTP-Relay.brevo.com.", 587, "first", Some(SECRET)),
    )
    .await;
    let cloud = app.resolve::<Cloud>().await;
    let raw = acloud_core::testing::settings::stored(&cloud.base, "outgoing.server")
        .await
        .expect("read");
    assert!(!raw.expect("stored").contains(SECRET));
    let page = app.get(PAGE).acting_as(&admin).await;
    page.assert_ok()
        .assert_inertia()
        .equals("server.host", "smtp-relay.brevo.com")
        .equals("server.hasPassword", true);
    assert!(!page.text().contains(SECRET));

    save(
        &app,
        &admin,
        form("smtp-relay.brevo.com", 465, "first", None),
    )
    .await;
    app.get(PAGE)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("server.port", 465)
        .equals("server.hasPassword", true);
    for changed in [
        form("smtp-relay.brevo.com", 465, "second", None),
        form("elsewhere.example.org", 465, "first", None),
    ] {
        app.put(PAGE)
            .acting_as(&admin)
            .from(PAGE)
            .json(changed)
            .header("accept", support::VISIT)
            .await
            .assert_redirect_back_with_errors(&["password"]);
    }
}

#[laravel::test(app = support::app)]
async fn a_wrong_host_or_sender_is_refused_and_no_user_name_means_no_login(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mut no_sender = form("relay.example.org", 587, "", None);
    no_sender["sender"] = json!("nobody");
    for (field, refused) in [
        ("host", form("not a host", 587, "", Some(SECRET))),
        ("sender", no_sender),
    ] {
        app.put(PAGE)
            .acting_as(&admin)
            .from(PAGE)
            .json(refused)
            .header("accept", support::VISIT)
            .await
            .assert_redirect_back_with_errors(&[field])
            .assert_session_missing_input("password");
    }
    save(
        &app,
        &admin,
        form("relay.example.org", 25, "", Some(SECRET)),
    )
    .await;
    app.get(PAGE)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("server.hasPassword", false);
}

#[laravel::test(app = support::app)]
async fn the_test_needs_a_server_and_says_why_one_does_not_answer(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let to = json!({"to": "ann@example.org"});
    app.post(PROBE)
        .acting_as(&admin)
        .from(PAGE)
        .json(to.clone())
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_with_errors(&["server"]);
    save(&app, &admin, form("localhost", 1, "", None)).await;
    let probe = app
        .post(PROBE)
        .acting_as(&admin)
        .from(PAGE)
        .json(to)
        .header("accept", support::VISIT)
        .await;
    probe.assert_redirect_back_without_errors();
    let page = app
        .get(PAGE)
        .acting_as(&admin)
        .with_cookies_from(&probe)
        .await;
    page.assert_inertia().flash("sendingTest.ok", false);
    assert!(
        page.text().contains("localhost did not answer"),
        "{}",
        page.text()
    );
    app.delete(PAGE)
        .acting_as(&admin)
        .from(PAGE)
        .await
        .assert_redirect_back();
    let cloud = app.resolve::<Cloud>().await;
    assert!(cloud.outgoing.server().await.expect("read").is_none());
}

fn was_sent_encrypted(seen: &[String]) {
    assert_eq!(seen[1], "open STARTTLS", "{seen:?}");
    assert_eq!(
        seen.iter().filter(|line| line.starts_with("open")).count(),
        2
    );
    for expected in [
        "tls EHLO cloud.example.org",
        "tls MAIL FROM:<cloud@example.org>",
        "tls Subject: Lunch",
        "tls ..",
    ] {
        assert!(
            seen.iter().any(|line| line == expected),
            "{expected}: {seen:?}"
        );
    }
    assert!(seen.iter().any(|line| line.starts_with("tls AUTH PLAIN ")));
}

#[laravel::test(app = support::app)]
async fn a_due_message_goes_out_encrypted_and_each_recipient_gets_its_own_answer(app: Application) {
    let server = mail_server(true).await;
    let relay = server.is_set_up(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    let to = ["bob@example.net", "gone@example.net", "busy@example.net"];
    let id = aging::queue_message(&cloud.db, ann, &to)
        .await
        .expect("queue");

    assert_eq!(relay.send_due().await.expect("send"), 1);

    let (state, statuses, details) = aging::message_statuses(&cloud.db, id)
        .await
        .expect("statuses");
    assert_eq!(state, "sending");
    assert_eq!(statuses, ["delivered", "failed", "pending"]);
    assert!(details[1].contains("nobody here"), "{details:?}");
    was_sent_encrypted(&server.seen());
}

#[laravel::test(app = support::app)]
async fn a_server_without_encryption_gets_neither_the_login_nor_the_message(app: Application) {
    let server = mail_server(false).await;
    let relay = server.is_set_up(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    let id = aging::queue_message(&cloud.db, ann, &["bob@example.net"])
        .await
        .expect("queue");

    relay.send_due().await.expect("send");

    let (state, statuses, details) = aging::message_statuses(&cloud.db, id)
        .await
        .expect("statuses");
    assert_eq!(
        (state.as_str(), statuses[0].as_str()),
        ("sending", "pending")
    );
    assert!(
        details[0].contains("does not offer STARTTLS"),
        "{details:?}"
    );
    let seen = server.seen();
    assert!(
        seen.iter().all(|line| line.starts_with("open EHLO")),
        "{seen:?}"
    );
}

#[laravel::test(app = support::app)]
async fn a_server_with_an_unknown_certificate_gets_nothing(app: Application) {
    let server = mail_server(true).await;
    server.is_set_up(&app).await;
    let admin = support::member(&app, "second", true).await;

    let probe = app
        .post(PROBE)
        .acting_as(&admin)
        .from(PAGE)
        .json(json!({"to": "ann@example.org"}))
        .header("accept", support::VISIT)
        .await;
    probe.assert_redirect_back_without_errors();

    app.get(PAGE)
        .acting_as(&admin)
        .with_cookies_from(&probe)
        .await
        .assert_inertia()
        .flash("sendingTest.ok", false);
    let seen = server.seen();
    assert!(seen.iter().all(|line| line.starts_with("open")), "{seen:?}");
}

#[laravel::test(app = support::app)]
async fn without_a_server_messages_wait(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    let id = aging::queue_message(&cloud.db, ann, &["bob@example.net"])
        .await
        .expect("queue");

    app.tick("outgoing-messages").await.expect("the tick runs");

    let (state, ..) = aging::message_statuses(&cloud.db, id).await.expect("state");
    assert_eq!(state, "waiting");
}
