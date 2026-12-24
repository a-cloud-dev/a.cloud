use acloud_core::mail::{AppendOptions, Role};
use acloud_core::search::Mode;
use bytes::Bytes;
use sqlx::PgPool;

use crate::kit::{hits, request, titles};

const CANARY: &str = "zebramail";

fn message(subject: &str, body: &str) -> Bytes {
    Bytes::from(format!(
        "From: Ann <ann@sender.example>\r\nTo: bob@here.example\r\nSubject: {subject}\r\nMessage-ID: <{}@test.example>\r\nDate: Mon, 14 Dec 2026 10:00:00 +0000\r\n\r\n{body}\r\n",
        acloud_core::secret::random_token(10).to_lowercase()
    ))
}

async fn put(w: &crate::common::World, user: i64, role: Role, subject: &str, body: &str) {
    let mailbox = w.cloud.mail.mailbox_by_role(user, role).await.unwrap().id;
    w.cloud
        .mail
        .append(
            user,
            mailbox,
            message(subject, body),
            AppendOptions::default(),
        )
        .await
        .unwrap();
}

async fn ask(cloud: &acloud_core::Cloud, user: i64, query: &str) -> acloud_core::search::Answer {
    cloud
        .search
        .search(&request(user, query, Mode::Full))
        .await
        .unwrap()
}

#[sqlx::test]
async fn mail_is_found_by_its_owner_only_and_drafts_trash_and_quotes_are_not_indexed(db: PgPool) {
    let w = crate::common::world(db);
    let bob = crate::common::user(&w, "bob").await;
    let eve = crate::common::user(&w, "eve").await;
    put(
        &w,
        bob,
        Role::Inbox,
        "Forecast",
        &format!("the {CANARY} forecast\r\n> quotedsecret line\r\n-- \r\nsignaturesecret"),
    )
    .await;
    put(&w, bob, Role::Drafts, "Draft", &format!("{CANARY} draft")).await;
    put(&w, bob, Role::Trash, "Trash", &format!("{CANARY} trash")).await;
    w.cloud.search.index_now().await.unwrap();
    let mine = ask(&w.cloud, bob, CANARY).await;
    assert_eq!(titles(&mine), ["Forecast"]);
    assert!(hits(&mine)[0].snippet.is_some());
    assert!(hits(&ask(&w.cloud, bob, "quotedsecret").await).is_empty());
    assert!(hits(&ask(&w.cloud, bob, "signaturesecret").await).is_empty());
    let theirs = ask(&w.cloud, eve, CANARY).await;
    assert!(hits(&theirs).is_empty());
    assert!(!serde_json::to_string(&theirs).unwrap().contains("Forecast"));
    let instant = w
        .cloud
        .search
        .search(&request(eve, "Forecast", Mode::Instant))
        .await
        .unwrap();
    assert!(hits(&instant).is_empty());
}

#[sqlx::test]
async fn a_deleted_mail_is_hidden_at_once_and_unindexed_later(db: PgPool) {
    let w = crate::common::world(db);
    let bob = crate::common::user(&w, "bob").await;
    put(&w, bob, Role::Inbox, "Moving", &format!("{CANARY} moving")).await;
    w.cloud.search.index_now().await.unwrap();
    assert_eq!(hits(&ask(&w.cloud, bob, CANARY).await).len(), 1);
    sqlx::query("UPDATE mail_mailbox_messages SET is_deleted = TRUE")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(hits(&ask(&w.cloud, bob, CANARY).await).is_empty());
    w.cloud.search.index_now().await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM search_doc WHERE kind = 4")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
