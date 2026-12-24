use acloud_core::mail::{AddressKind, AppendOptions, Flags};
use bytes::Bytes;

use crate::harness::{Env, NOTES};

const LETTER: &str = "From: Grace <grace@example.org>\r\nTo: ada@example.test\r\n\
Subject: Lunch\r\nMessage-ID: <one@example.org>\r\nMIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\n\
Lunch at noon?\r\n--b\r\nContent-Type: text/csv\r\n\
Content-Disposition: attachment; filename=menu.csv\r\n\r\nsoup,3\r\n--b--\r\n";

async fn mail_env() -> (Env, i64) {
    let env = Env::new().await;
    let domain = env.cloud.mail.add_domain("example.test").await.unwrap();
    env.cloud
        .mail
        .add_address(domain.id, "ada", env.ada, AddressKind::Primary)
        .await
        .unwrap();
    let inbox = env
        .cloud
        .mail
        .mailbox_named(env.ada, "INBOX")
        .await
        .unwrap();
    env.cloud
        .mail
        .append(
            env.ada,
            inbox.id,
            Bytes::from(LETTER),
            AppendOptions::default(),
        )
        .await
        .unwrap();
    (env, inbox.id)
}

const ANSWER: &str = "From: ada@example.test\r\nTo: Grace <grace@example.org>\r\n\
Subject: Re: Lunch\r\nMessage-ID: <two@example.test>\r\nIn-Reply-To: <one@example.org>\r\n\
References: <one@example.org>\r\n\r\nYes, at noon.\r\n";
const ADVERT: &str = "From: shop@example.org\r\nTo: ada@example.test\r\n\
Subject: Sale\r\nMessage-ID: <three@example.org>\r\n\r\nCheap.\r\n";

async fn put(env: &Env, mailbox: &str, raw: &'static str, (flags, at): (Flags, i64)) {
    let mail = &env.cloud.mail;
    let place = mail.mailbox_named(env.ada, mailbox).await.unwrap();
    let options = AppendOptions {
        flags,
        internal_date: Some(at),
    };
    mail.append(env.ada, place.id, Bytes::from(raw), options)
        .await
        .unwrap();
}

fn after_ok(line: &str) -> &str {
    line.strip_prefix("ok:").unwrap_or_else(|| panic!("{line}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_is_listed_read_marked_moved_and_reported_as_changed() {
    let (env, inbox) = mail_env().await;
    let inbox = inbox.to_string();

    let first = env
        .notes(&[&["changes", ""], &["threads", &inbox, "", "", "10"]])
        .await;
    let token = after_ok(&first[0]).trim_end_matches('#').to_owned();
    let listed = after_ok(&first[1]).to_owned();
    let mut fields = listed.trim_end_matches('#').split(':');
    let (thread, message) = (fields.next().unwrap(), fields.nth(2).unwrap());

    assert!(
        listed.starts_with(&format!("{thread}:Lunch:1/1:")),
        "{listed}"
    );
    let boxes = env.notes(&[&["mailboxes"]]).await;
    let junk = after_ok(&boxes[0])
        .split(',')
        .find_map(|one| one.strip_prefix("Junk="))
        .and_then(|one| one.split(':').next())
        .unwrap()
        .to_owned();

    let lines = env
        .notes(&[
            &["read", message],
            &["part", message, "0"],
            &["star", thread],
            &["read", message],
            &["move", thread, &junk],
            &["threads", &inbox, "", "", "10"],
            &["threads", "", "lunch", "", "10"],
            &["changes", &token],
        ])
        .await;

    assert_eq!(lines[0], "ok:Lunch|Lunch at noon?|false|menu.csv");
    assert_eq!(lines[1], "ok:menu.csv:6");
    assert_eq!(lines[3], "ok:Lunch|Lunch at noon?|true|menu.csv");
    assert_eq!(lines[5], "ok:#");
    assert_eq!(lines[6], "ok:#");
    assert!(
        after_ok(&lines[7]).contains(&format!("{thread}:true")),
        "{}",
        lines[7]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_of_another_person_can_be_seen_or_touched() {
    let (env, inbox) = mail_env().await;
    let own = env
        .notes(&[&["threads", &inbox.to_string(), "", "", "10"]])
        .await;
    let message = after_ok(&own[0])
        .trim_end_matches('#')
        .rsplit(':')
        .next()
        .unwrap()
        .to_owned();
    let thread = after_ok(&own[0]).split(':').next().unwrap().to_owned();

    let bob = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["threads", &inbox.to_string(), "", "", "10"],
                &["read", &message],
                &["part", &message, "0"],
                &["remove", &thread],
                &["send", "ada@example.test", "x@example.org", "Hi", "k1"],
            ],
        )
        .await;
    let still = env.notes(&[&["read", &message]]).await;

    assert_eq!(bob[..3], ["ok:#", "ok:", "err:not-found:"]);
    assert_eq!(bob[4], "err:denied:");
    assert_eq!(still[0], "ok:Lunch|Lunch at noon?|false|menu.csv");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_waits_for_its_undo_time_once_per_key_and_can_be_taken_back() {
    let (env, _) = mail_env().await;

    let lines = env
        .notes(&[
            &[
                "draft",
                "ada@example.test",
                "grace@example.org",
                "Plan",
                "d1",
            ],
            &[
                "draft",
                "ada@example.test",
                "grace@example.org",
                "Plan",
                "d1",
            ],
            &[
                "send",
                "ada@example.test",
                "grace@example.org",
                "Report",
                "k1",
            ],
            &[
                "send",
                "ada@example.test",
                "grace@example.org",
                "Report",
                "k1",
            ],
        ])
        .await;
    let id = after_ok(&lines[2]).split(':').next().unwrap().to_owned();
    let due = env.cloud.mail.claim_outbox(10).await.unwrap();
    let taken = env.notes(&[&["cancel", &id], &["cancel", &id]]).await;

    assert_eq!(lines[0], lines[1]);
    assert_eq!(lines[2], lines[3]);
    assert!(lines[2].contains(":waiting:"), "{}", lines[2]);
    assert!(due.is_empty());
    assert_eq!(taken, ["ok:", "err:not-found:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn rules_vacation_and_signature_are_replaced_as_a_whole() {
    let (env, inbox) = mail_env().await;

    let lines = env
        .notes(&[
            &["configure", &inbox.to_string(), "Ada"],
            &["configure", &inbox.to_string(), "Ada L."],
            &["configure", "999999", "nobody"],
            &["settings"],
        ])
        .await;

    assert_eq!(lines[0], "ok:1|true|Ada");
    assert_eq!(lines[1], "ok:1|true|Ada L.");
    assert_eq!(lines[2], "err:not-found:");
    assert_eq!(lines[3], "ok:1|true|Ada L.");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_is_drawn_as_blocks_quoted_in_a_reply_and_hidden_from_others() {
    let (env, inbox) = mail_env().await;
    let own = env
        .notes(&[&["threads", &inbox.to_string(), "", "", "10"]])
        .await;
    let message = after_ok(&own[0])
        .trim_end_matches('#')
        .rsplit(':')
        .next()
        .unwrap()
        .to_owned();

    let lines = env
        .notes(&[
            &["display", &message],
            &["reply", "ada@example.test", "grace@example.org", &message],
        ])
        .await;
    let written = env.notes(&[&["read", after_ok(&lines[1])]]).await;
    let bob = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["display", &message],
                &["reply", "ada@example.test", "grace@example.org", &message],
            ],
        )
        .await;

    assert!(lines[0].starts_with("ok:0|["), "{}", lines[0]);
    assert!(lines[0].contains("Lunch at noon?"), "{}", lines[0]);
    assert!(
        written[0].contains("**Agreed**") || written[0].contains("Agreed"),
        "{}",
        written[0]
    );
    assert!(written[0].contains("> Lunch at noon?"), "{}", written[0]);
    assert_eq!(bob, ["err:not-found:", "err:denied:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marked_conversation_stays_in_its_list_after_an_answer() {
    let env = Env::new().await;
    let marked = Flags {
        flagged: true,
        keywords: vec!["work".to_owned()],
        ..Flags::default()
    };
    let read = Flags {
        seen: true,
        ..Flags::default()
    };
    put(&env, "INBOX", LETTER, (marked.clone(), 1_000)).await;
    put(&env, "Sent", ANSWER, (read, 2_000)).await;
    put(&env, "Junk", ADVERT, (marked, 3_000)).await;

    let lines = env
        .notes(&[
            &["marked", "starred"],
            &["marked", "unread"],
            &["marked", "label=work"],
            &["marked", "label=home"],
        ])
        .await;

    for line in &lines[..3] {
        assert!(line.contains(":Re: Lunch:1/2:"), "{line}");
        assert!(!line.contains("Sale"), "{line}");
    }
    assert_eq!(lines[3], "ok:#");
}
