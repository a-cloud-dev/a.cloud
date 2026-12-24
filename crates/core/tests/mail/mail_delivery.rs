use acloud_core::mail::{DeliveryOptions, MAX_MESSAGE_BYTES, RecipientOutcome, Role};
use acloud_core::{Error, StoredBlob};
use bytes::Bytes;
use sqlx::PgPool;

use crate::support::{blob_bytes, count_blob_files, inbox, raw, simple, user, world};

#[sqlx::test]
async fn delivery_to_two_users_stores_the_blob_once_and_one_row_each(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let report = w
        .cloud
        .mail
        .deliver(&[ann, bob, ann], simple("hi"))
        .await
        .unwrap();
    assert_eq!(report.recipients.len(), 2);
    assert!(
        report
            .recipients
            .iter()
            .all(|(_, o)| matches!(o, RecipientOutcome::Delivered(_)))
    );
    assert_eq!(count_blob_files(&w), 1);
    let hashes: Vec<String> = sqlx::query_scalar("SELECT DISTINCT blob FROM mail_messages")
        .fetch_all(&w.db)
        .await
        .unwrap();
    assert_eq!(hashes, std::slice::from_ref(&report.blob));
    for user_id in [ann, bob] {
        let inbox = inbox(&w, user_id).await;
        let rows = w.cloud.mail.fetch(user_id, inbox, &[1]).await.unwrap();
        assert_eq!(rows[0].subject, "hi");
        assert_eq!(rows[0].internal_date, rows[0].received_at);
    }
}

#[sqlx::test]
async fn a_message_is_committed_and_its_blob_synced_and_readable_before_deliver_returns(
    db: PgPool,
) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let input = simple("durable");
    let report = w.cloud.mail.deliver(&[ann], input.clone()).await.unwrap();

    let mut other = w.db.acquire().await.unwrap();
    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM mail_messages WHERE blob = $1")
        .bind(&report.blob)
        .fetch_one(&mut *other)
        .await
        .unwrap();
    assert_eq!(visible, 1);
    let on_disk = std::fs::read(w.cloud.files.blobs().path(&report.blob).unwrap()).unwrap();
    assert_eq!(on_disk, input.to_vec());
    assert_eq!(blob_bytes(&w, &report.blob).await, input.to_vec());
    assert_eq!(report.size, i64::try_from(input.len()).unwrap());
    let stored = StoredBlob {
        hash: report.blob,
        size: report.size,
    };
    assert_eq!(stored.hash.len(), 64);
}

#[sqlx::test]
async fn a_delivery_key_makes_retries_idempotent(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let options = DeliveryOptions {
        key: Some("smtp-session-7/1".into()),
        ..DeliveryOptions::default()
    };
    let message = simple("once");
    let first = w
        .cloud
        .mail
        .deliver_with(&[ann], message.clone(), &options)
        .await
        .unwrap();
    assert!(matches!(
        first.recipients[0].1,
        RecipientOutcome::Delivered(_)
    ));
    let retry = w
        .cloud
        .mail
        .deliver_with(&[ann, bob], message, &options)
        .await
        .unwrap();
    assert_eq!(retry.recipients[0].1, RecipientOutcome::Duplicate);
    assert!(matches!(
        retry.recipients[1].1,
        RecipientOutcome::Delivered(_)
    ));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM mail_messages")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(rows, 2);
    let uids = w
        .cloud
        .mail
        .all_uids(ann, inbox(&w, ann).await)
        .await
        .unwrap();
    assert_eq!(uids, [1]);
    let bad = DeliveryOptions {
        key: Some("a\nb".into()),
        ..DeliveryOptions::default()
    };
    assert!(
        w.cloud
            .mail
            .deliver_with(&[ann], simple("x"), &bad)
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn a_full_quota_refuses_that_recipient_only(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    sqlx::query("UPDATE users SET quota_bytes = 2000 WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let big = raw("big", "a@b.example", "c@d.example", &"x".repeat(1500));
    let first = w
        .cloud
        .mail
        .deliver(&[ann, bob], big.clone())
        .await
        .unwrap();
    assert!(matches!(
        first.recipients[0].1,
        RecipientOutcome::Delivered(_)
    ));
    let second = w.cloud.mail.deliver(&[ann, bob], big).await.unwrap();
    assert_eq!(second.recipients[0].1, RecipientOutcome::QuotaExceeded);
    assert!(matches!(
        second.recipients[1].1,
        RecipientOutcome::Delivered(_)
    ));
    let held: i64 = sqlx::query_scalar("SELECT count(*) FROM mail_messages WHERE user_id = $1")
        .bind(ann)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(held, 1);
    let appended = w
        .cloud
        .mail
        .append(
            ann,
            inbox(&w, ann).await,
            raw("big", "a@b.example", "c@d.example", &"y".repeat(1500)),
            Default::default(),
        )
        .await;
    assert!(matches!(appended, Err(Error::QuotaExceeded)));
}

#[sqlx::test]
async fn an_oversize_message_is_refused_and_nothing_is_stored(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let limit = usize::try_from(MAX_MESSAGE_BYTES).unwrap();
    let mut huge = b"Subject: big\r\n\r\n".to_vec();
    huge.resize(limit + 1, b'x');
    let refused = w.cloud.mail.deliver(&[ann], Bytes::from(huge)).await;
    assert!(matches!(
        refused,
        Err(Error::Invalid {
            field: "message",
            ..
        })
    ));
    assert_eq!(count_blob_files(&w), 0);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM mail_messages")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(rows, 0);

    let mut exact = b"Subject: edge\r\n\r\n".to_vec();
    exact.resize(limit, b'x');
    let report = w
        .cloud
        .mail
        .deliver(&[ann], Bytes::from(exact))
        .await
        .unwrap();
    assert_eq!(report.size, MAX_MESSAGE_BYTES);
}

#[sqlx::test]
async fn unknown_disabled_and_empty_recipient_lists_are_handled(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(bob)
        .execute(&w.db)
        .await
        .unwrap();
    let report = w
        .cloud
        .mail
        .deliver(&[ann, bob, 987_654], simple("x"))
        .await
        .unwrap();
    assert!(matches!(
        report.recipients[0].1,
        RecipientOutcome::Delivered(_)
    ));
    assert_eq!(report.recipients[1].1, RecipientOutcome::Rejected);
    assert_eq!(report.recipients[2].1, RecipientOutcome::Rejected);
    assert!(w.cloud.mail.deliver(&[], simple("x")).await.is_err());
}

#[sqlx::test]
async fn delivery_can_target_another_role_such_as_junk(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let options = DeliveryOptions {
        role: Some(Role::Junk),
        ..DeliveryOptions::default()
    };
    w.cloud
        .mail
        .deliver_with(&[ann], simple("spam"), &options)
        .await
        .unwrap();
    let junk = w.cloud.mail.mailbox_by_role(ann, Role::Junk).await.unwrap();
    assert_eq!(w.cloud.mail.all_uids(ann, junk.id).await.unwrap(), [1]);
    assert!(
        w.cloud
            .mail
            .all_uids(ann, inbox(&w, ann).await)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn a_message_in_the_inbox_notifies_only_its_recipient(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    w.cloud.mail.deliver(&[ann], simple("hello")).await.unwrap();

    let seen = w.cloud.notifications.list(ann, 10, None).await.unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].app, "mail");
    assert_eq!(seen[0].kind, "received");
    assert!(seen[0].title.contains("hello"));
    let inbox = inbox(&w, ann).await;
    assert!(
        seen[0]
            .href
            .as_deref()
            .is_some_and(|href| href.starts_with(&format!("/mail/folders/{inbox}?thread=")))
    );
    assert!(
        w.cloud
            .notifications
            .list(bob, 10, None)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn a_message_filed_elsewhere_does_not_notify(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let options = DeliveryOptions {
        role: Some(Role::Drafts),
        ..DeliveryOptions::default()
    };
    w.cloud
        .mail
        .deliver_with(&[ann], simple("draft"), &options)
        .await
        .unwrap();
    assert!(
        w.cloud
            .notifications
            .list(ann, 10, None)
            .await
            .unwrap()
            .is_empty()
    );
}
