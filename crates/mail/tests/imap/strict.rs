use std::time::Duration;

use acloud_mail::imap::{Limits, TlsMode};
use imap_codec::ResponseCodec;
use imap_codec::decode::Decoder;
use sqlx::PgPool;

use crate::support::{Client, fast_limits, session, start_with, token, user, world};

fn parses(text: &str) {
    let codec = ResponseCodec::new();
    let mut rest = text.as_bytes();
    while !rest.is_empty() {
        let decoded = codec.decode(rest);
        let shown: String = String::from_utf8_lossy(rest).chars().take(400).collect();
        assert!(
            decoded.is_ok(),
            "the strict codec rejected {:?} at: {shown}",
            decoded.as_ref().err()
        );
        let Ok((remaining, _)) = decoded else {
            return;
        };
        rest = remaining;
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn im_58_responses_for_hostile_and_normal_mail_parse_with_a_strict_codec(db: PgPool) {
    let w = world(db);
    let server = start_with(&w, TlsMode::Implicit, fast_limits()).await;
    let (_, mut c) = session(&w, &server, "ann").await;
    let bodies = [
        "From: A <a@b.example>\r\nSubject: =?utf-8?q?h=C3=A9?=\r\nTo: x@y.example, \"Q, R\" <q@r.example>\r\nContent-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nhi\r\n--b\r\nContent-Type: message/rfc822\r\n\r\nSubject: in\r\n\r\nx\r\n--b--\r\n",
        "Subject: ü plain 8bit\r\n\r\nbody",
        "Content-Type: multipart/mixed; boundary=\"x\"\r\n\r\n--x\r\nContent-Type: message/rfc822\r\n\r\nContent-Type: multipart/mixed; boundary=\"x\"\r\n\r\n--x--\r\n",
        "From: weird\r\n\r\n",
    ];
    for body in bodies {
        assert!(c.append_raw("INBOX", "(\\Seen $x)", body).await.ok());
    }
    assert!(c.select("INBOX").await.ok());

    let fetch = c
        .cmd("FETCH 1:4 (UID FLAGS INTERNALDATE RFC822.SIZE ENVELOPE BODYSTRUCTURE BODY)")
        .await;
    let list = c.cmd("LIST \"\" \"*\" RETURN (CHILDREN)").await;
    let status = c.cmd("STATUS INBOX (MESSAGES UIDNEXT)").await;

    parses(&format!("{}{}\r\n", fetch.text, fetch.tagged));
    parses(&list.text);
    parses(&status.text);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn im_05_mailbox_names_with_line_breaks_cannot_inject_responses(db: PgPool) {
    let w = world(db);
    let server = start_with(&w, TlsMode::Implicit, fast_limits()).await;
    let (_, mut c) = session(&w, &server, "ann").await;

    c.write(b"c1 CREATE {16}\r\n").await;
    assert!(c.line().await.starts_with('+'));
    c.write(b"x\r\n* 99 EXISTS\r\n\r\n").await;
    let created = c.until("c1").await;
    let list = c.cmd("LIST \"\" \"*\"").await;

    assert!(created.no() || created.bad(), "{}", created.tagged);
    assert!(
        !list.text.lines().any(|line| line.starts_with("* 99")),
        "{}",
        list.text
    );
    assert!(c.cmd("ENABLE UTF8=ACCEPT").await.ok());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn im_19_copy_into_a_folder_that_holds_the_message_succeeds_and_pipelined_store_expunge_run_in_order(
    db: PgPool,
) {
    let w = world(db);
    let server = start_with(&w, TlsMode::Implicit, fast_limits()).await;
    let (_, mut c) = session(&w, &server, "ann").await;
    assert!(c.put("INBOX", "dup").await.ok());
    assert!(c.put("INBOX", "tail").await.ok());
    assert!(c.cmd("CREATE Copies").await.ok());
    assert!(c.select("INBOX").await.ok());

    let first = c.cmd("COPY 1 Copies").await;
    let second = c.cmd("COPY 1 Copies").await;
    c.write(b"p1 STORE 1 +FLAGS (\\Deleted)\r\np2 EXPUNGE\r\np3 UID FETCH 1:* (FLAGS)\r\n")
        .await;
    let store = c.until("p1").await;
    let expunge = c.until("p2").await;
    let fetch = c.until("p3").await;

    assert!(
        first.ok() && second.ok() && second.tagged.contains("COPYUID"),
        "{}",
        second.tagged
    );
    assert!(
        store.has("\\Deleted") && expunge.has("* 1 EXPUNGE"),
        "{} {}",
        store.text,
        expunge.text
    );
    assert!(
        fetch.has("* 1 FETCH (UID 2 FLAGS ())") && !fetch.has("UID 1 "),
        "{}",
        fetch.text
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn im_36_a_client_that_never_reads_is_dropped_at_the_write_timeout(db: PgPool) {
    let w = world(db);
    let limits = Limits {
        write_timeout: Duration::from_millis(700),
        ..fast_limits()
    };
    let server = start_with(&w, TlsMode::Implicit, limits).await;
    let (_, mut c) = session(&w, &server, "ann").await;
    let big = "z".repeat(3_000_000);
    assert!(
        c.append_raw("INBOX", "", &format!("Subject: big\r\n\r\n{big}"))
            .await
            .ok()
    );
    assert!(c.select("INBOX").await.ok());

    let mut flood = String::new();
    for n in 0..60 {
        flood.push_str(&format!("f{n} FETCH 1 BODY.PEEK[]\r\n"));
    }
    c.try_write(flood.as_bytes()).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut received = 0_usize;
    while let Some(line) = c.try_line().await {
        received += line.len();
        if received > 60 * 3_000_000 {
            break;
        }
    }

    assert!(
        received < 60 * 3_000_000,
        "the server kept writing to a client that does not read: {received}"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn au_13_failure_delays_run_in_parallel_without_blocking_other_connections(db: PgPool) {
    let w = world(db);
    user(&w, "ann").await;
    let limits = Limits {
        auth_failure_delay: Duration::from_millis(600),
        connections_per_ip: 50,
        ..Limits::default()
    };
    let server = start_with(&w, TlsMode::Implicit, limits).await;
    let started = std::time::Instant::now();
    let mut tasks = Vec::new();
    for n in 0..20 {
        let (addr, der) = (server.addr, server.certificate.der.clone());
        tasks.push(tokio::spawn(async move {
            let mut client = Client::connect_with(addr, der).await;
            client
                .cmd(&format!("LOGIN user{n} {}", "w".repeat(72)))
                .await
                .no()
        }));
    }
    let id = w.cloud.users.find_by_username("ann").await.unwrap().id;
    let secret = token(&w, id).await.1;
    let mut good = Client::connect(&server).await;
    let timer = std::time::Instant::now();
    assert!(good.cmd(&format!("LOGIN ann {secret}")).await.ok());
    let good_took = timer.elapsed();
    for task in tasks {
        assert!(task.await.unwrap());
    }

    assert!(good_took < Duration::from_millis(550), "{good_took:?}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

#[cfg_attr(
    not(target_os = "linux"),
    ignore = "reads /proc/self/statm, which exists on Linux only"
)]
#[sqlx::test(migrations = "../core/migrations")]
async fn im_01_floods_do_not_grow_the_process_memory(db: PgPool) {
    fn resident_kib() -> u64 {
        let statm = std::fs::read_to_string("/proc/self/statm").unwrap();
        statm
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u64>()
            .unwrap()
            * 4
    }
    let w = world(db);
    let server = start_with(&w, TlsMode::Implicit, fast_limits()).await;
    let before = resident_kib();
    for _ in 0..20 {
        let mut client = Client::connect(&server).await;
        client.try_write(b"a1 LOGIN \"").await;
        for _ in 0..64 {
            if !client.try_write(&vec![b'a'; 64 * 1024]).await {
                break;
            }
        }
        assert!(client.closed().await);
    }
    let growth = resident_kib().saturating_sub(before);

    assert!(growth < 64 * 1024, "resident memory grew by {growth} KiB");
}
