use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::support::{
    Client, Tuning, audit_count, deliver, message, messages, start, submission, token_login, world,
};

async fn tls_client(running: &crate::support::Running) -> Client {
    let mut client = Client::greeting(running.submission).await;
    client.ehlo().await;
    client.expect("STARTTLS", 220).await;
    client.upgrade(&running.certificate).await;
    client.ehlo().await;
    client
}

fn b64(text: &str) -> String {
    STANDARD.encode(text)
}

#[tokio::test]
async fn au_10_only_app_tokens_work_and_the_account_password_never_does() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    let mut client = tls_client(&running).await;
    let (code, _) = token_login(&mut client, "alice", "correct horse battery").await;
    assert_eq!(code, 535);
    let (code, _) = token_login(&mut client, "alice", &world.alice_token).await;
    assert_eq!(code, 235);
}

#[tokio::test]
async fn sm_09_the_three_login_dialogues_outlook_uses_all_work() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    let user = b64("alice");
    let secret = b64(&world.alice_token);
    let mut client = tls_client(&running).await;
    client.send(format!("AUTH LOGIN {user}\r\n")).await;
    assert_eq!(client.reply().await.0, 334);
    assert_eq!(client.cmd(&secret).await.0, 235);
    let mut client = tls_client(&running).await;
    let (code, text) = client.cmd("AUTH LOGIN").await;
    assert_eq!(code, 334);
    assert_eq!(text.trim(), "334 VXNlcm5hbWU6");
    let (code, text) = client.cmd(&user).await;
    assert_eq!((code, text.trim()), (334, "334 UGFzc3dvcmQ6"));
    assert_eq!(client.cmd(&secret).await.0, 235);
    let mut client = tls_client(&running).await;
    assert_eq!(client.cmd("AUTH LOGIN =").await.0, 334);
    assert_eq!(client.cmd(&user).await.0, 334);
    assert_eq!(client.cmd(&secret).await.0, 235);
    let mut client = tls_client(&running).await;
    let (code, text) = client.cmd("AUTH PLAIN").await;
    assert_eq!((code, text.trim()), (334, "334"));
    assert_eq!(
        client
            .cmd(&b64(&format!("\0alice\0{}", world.alice_token)))
            .await
            .0,
        235
    );
}

#[tokio::test]
async fn au_12_malformed_sasl_input_is_refused_without_a_login() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    let mut client = tls_client(&running).await;
    assert_eq!(client.cmd("AUTH PLAIN !!!notbase64").await.0, 501);
    assert_eq!(
        client
            .cmd(&format!("AUTH PLAIN {}", b64("alice\0only-two")))
            .await
            .0,
        501
    );
    assert_eq!(
        client
            .cmd(&format!("AUTH PLAIN {}", b64("bob\0alice\0x")))
            .await
            .0,
        535
    );
    assert_eq!(
        client
            .cmd(&format!("AUTH PLAIN {}", b64("\0alice\0")))
            .await
            .0,
        535
    );
    assert_eq!(
        client
            .cmd(&format!(
                "AUTH PLAIN {}",
                b64(&format!("\0alice\0{}", "x".repeat(2000)))
            ))
            .await
            .0,
        535
    );
    assert_eq!(client.cmd("AUTH PLAIN *").await.0, 501);
    let huge = "A".repeat(10 * 1024 * 1024);
    client
        .send_ignoring_errors(format!("AUTH PLAIN {huge}\r\n"))
        .await;
    assert!(client.closed().await);
}

#[tokio::test]
async fn au_13_three_failures_end_the_session_and_each_waits_without_blocking_others() {
    let world = world().await;
    let mut tuning = Tuning::default();
    tuning.submission.auth_failure_delay = Duration::from_millis(400);
    let running = start(&world, tuning).await;
    let started = Instant::now();
    let mut tasks = Vec::new();
    for index in 0..8 {
        let address = running.submission;
        let certificate = crate::support::Certificate {
            der: running.certificate.der.clone(),
            cert_path: running.certificate.cert_path.clone(),
            key_path: running.certificate.key_path.clone(),
        };
        tasks.push(tokio::spawn(async move {
            let mut client = Client::greeting(address).await;
            client.ehlo().await;
            client.expect("STARTTLS", 220).await;
            client.upgrade(&certificate).await;
            client.ehlo().await;
            let login = format!("ghost{index}");
            for _ in 0..3 {
                assert_eq!(token_login(&mut client, &login, "wrong").await.0, 535);
            }
            assert!(client.closed().await);
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn au_03_a_revoked_app_token_ends_the_session_at_the_next_command() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    let mut client = submission(&running, &world, "alice").await;
    world
        .cloud
        .tokens
        .revoke_secret(world.alice, &world.alice_token)
        .await
        .unwrap();
    let (code, text) = client.cmd("MAIL FROM:<alice@here.example>").await;
    assert_eq!(code, 421, "{text}");
    assert!(text.contains("4.7.0"));
    assert!(client.closed().await);
}

#[cfg_attr(
    not(target_os = "linux"),
    ignore = "binds 127.0.0.2, which only Linux routes to the loopback device"
)]
#[tokio::test]
async fn au_05_failures_from_one_address_do_not_lock_the_account_for_another() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    for _ in 0..4 {
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.2:0".parse().unwrap()).unwrap();
        let stream = socket.connect(running.submission).await.unwrap();
        let mut client = Client {
            wire: Some(crate::support::Wire::Plain(stream)),
            buffer: Vec::new(),
        };
        assert_eq!(client.reply().await.0, 220);
        client.ehlo().await;
        client.expect("STARTTLS", 220).await;
        client.upgrade(&running.certificate).await;
        client.ehlo().await;
        for _ in 0..3 {
            let (code, _) = token_login(&mut client, "alice", "wrong").await;
            assert!(code == 535 || code == 454);
        }
    }
    let mut client = tls_client(&running).await;
    assert_eq!(
        token_login(&mut client, "alice", &world.alice_token)
            .await
            .0,
        235
    );
}

#[tokio::test]
async fn au_31_no_secret_reaches_the_audit_trail_and_logins_are_audited() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    let mut client = tls_client(&running).await;
    let marker = "S3cr3t-PW-marker";
    token_login(&mut client, "alice", marker).await;
    token_login(&mut client, "alice", &world.alice_token).await;
    assert_eq!(audit_count(&world, "mail.smtp.login").await, 2);
    let filter = acloud_core::identity::AuditFilter::default();
    let events = world
        .cloud
        .identity
        .audit
        .search(&filter, 1000)
        .await
        .unwrap();
    let dump = format!("{events:?}");
    assert!(!dump.contains(marker));
    assert!(!dump.contains(&world.alice_token));
}

#[tokio::test]
async fn sb_10_the_envelope_sender_must_belong_to_the_account() {
    let world = world().await;
    let running = start(&world, Tuning::default()).await;
    let domain = world.cloud.mail.domains().await.unwrap().remove(0);
    world
        .cloud
        .mail
        .add_address(
            domain.id,
            "ally",
            world.alice,
            acloud_core::mail::AddressKind::Alias,
        )
        .await
        .unwrap();
    let mut client = submission(&running, &world, "alice").await;
    for (from, code) in [
        ("alice@here.example", 250),
        ("alice+news@here.example", 250),
        ("ally@here.example", 250),
        ("bob@here.example", 553),
        ("alice@elsewhere.example", 553),
        ("", 553),
    ] {
        let (got, text) = client.cmd(&format!("MAIL FROM:<{from}>")).await;
        assert_eq!(got, code, "{from}: {text}");
        client.expect("RSET", 250).await;
    }
}

#[tokio::test]
async fn sb_14_a_burst_of_messages_is_cut_by_the_hourly_limit() {
    let world = world().await;
    let mut tuning = Tuning::default();
    tuning.submission.max_messages = 1000;
    let running = start(&world, tuning).await;
    let mut client = submission(&running, &world, "alice").await;
    let mut cut = false;
    for index in 0..120 {
        let body = message(
            "alice@here.example",
            "bob@here.example",
            &format!("m{index}"),
        );
        let (code, _) = deliver(&mut client, "alice@here.example", "bob@here.example", &body).await;
        if code == 452 {
            cut = true;
            break;
        }
        assert_eq!(code, 250);
    }
    assert!(cut);
    assert_eq!(messages(&world, world.bob).await.len(), 100);
}
