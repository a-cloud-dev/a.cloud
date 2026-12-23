use acloud_core::backup::AppKey;
use acloud_core::chat::{Membership, NewDevice};
use acloud_core::{Cloud, CloudConfig, Error};
use serde_json::json;
use sqlx::{PgPool, Row};

use crate::common::*;

const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-chat-tests",
    from_environment: true,
};

async fn admin(s: &Setup) -> i64 {
    let id = user(s, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await
        .unwrap();
    id
}

async fn count(s: &Setup, table: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
        .fetch_one(&s.db)
        .await
        .unwrap()
}

async fn with_chat_footprint(s: &Setup, bob: i64) -> (String, String) {
    let chat = &s.cloud.chat;
    let (device, token) = chat
        .create_device(&NewDevice {
            user_id: bob,
            device_id: None,
            display_name: "Phone",
            ip: "",
        })
        .await
        .unwrap();
    chat.upload_device_keys(bob, &device.device_id, &json!({"k": 1}))
        .await
        .unwrap();
    chat.upload_one_time_keys(
        bob,
        &device.device_id,
        &[acloud_core::chat::OneTimeKey {
            algorithm: "a".to_owned(),
            key_id: "1".to_owned(),
            key: json!({}),
        }],
    )
    .await
    .unwrap();
    chat.upload_cross_signing_keys(bob, &[("master".to_owned(), json!({"m": 1}))])
        .await
        .unwrap();
    chat.create_backup_version(bob, "alg", &json!({}))
        .await
        .unwrap();
    chat.set_account_data(bob, None, "m.push_rules", &json!({}))
        .await
        .unwrap();
    chat.send_to_device(
        "@x:y",
        "m.dummy",
        &[acloud_core::chat::ToDeviceDelivery {
            user_id: bob,
            device_id: None,
            content: json!({}),
        }],
    )
    .await
    .unwrap();
    (device.device_id, token)
}

#[sqlx::test]
async fn account_data_is_per_user_and_per_room(db: PgPool) {
    let s = setup(db).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    let room = create_room(&s, "r", ("ann", ann)).await;
    let chat = &s.cloud.chat;
    let start = chat.max_ephemeral_pos().await.unwrap();
    chat.set_account_data(ann, None, "m.direct", &json!({"@x:y": [room]}))
        .await
        .unwrap();
    chat.set_account_data(
        ann,
        Some(&room),
        "m.tag",
        &json!({"tags": {"m.favourite": {}}}),
    )
    .await
    .unwrap();
    assert!(matches!(
        chat.set_account_data(bob, Some(&room), "m.tag", &json!({}))
            .await,
        Err(Error::Forbidden)
    ));
    chat.set_account_data(bob, None, "m.direct", &json!({}))
        .await
        .unwrap();

    assert_eq!(
        chat.account_data(ann, None, "m.direct")
            .await
            .unwrap()
            .unwrap()["@x:y"][0],
        room
    );
    assert!(
        chat.account_data(ann, None, "m.tag")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        chat.account_data(bob, Some(&room), "m.tag")
            .await
            .unwrap()
            .is_none()
    );
    let changes = chat.account_data_since(ann, start).await.unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(
        changes.iter().filter(|item| item.room_id.is_some()).count(),
        1
    );
    let latest = changes.iter().map(|item| item.stream_pos).max().unwrap();
    assert!(
        chat.account_data_since(ann, latest)
            .await
            .unwrap()
            .is_empty()
    );
    chat.set_account_data(ann, None, "m.direct", &json!({"new": true}))
        .await
        .unwrap();
    assert_eq!(chat.account_data_since(ann, latest).await.unwrap().len(), 1);
    assert!(
        chat.set_account_data(ann, None, "", &json!({}))
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn a_backup_and_restore_carries_every_chat_table(db: PgPool) {
    let s = setup(db).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    let room = create_room(&s, "r", ("ann", ann)).await;
    change_member(&s, &room, "bob", ("bob", bob), Membership::Join).await;
    let said = say(&s, &room, "bob", "persist me").await;
    with_chat_footprint(&s, bob).await;
    s.cloud
        .chat
        .set_receipt(&room, ann, "m.read", None, &said.event_id, 5)
        .await
        .unwrap();
    let body = bytes::Bytes::from_static(b"media bytes");
    let media = s
        .cloud
        .chat
        .store_media(
            bob,
            "text/plain",
            None,
            futures_util::stream::iter([Ok::<_, std::io::Error>(body)]),
            None,
        )
        .await
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    let manifest = s.cloud.backups.create(dir.path(), KEY).await.unwrap();
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT relname::text FROM pg_class WHERE relkind = 'r' AND relname LIKE 'chat\\_%' ORDER BY relname",
    )
    .fetch_all(&s.db)
    .await
    .unwrap();
    assert_eq!(tables.len(), 27);
    for table in &tables {
        assert!(
            manifest.tables.iter().any(|entry| &entry.name == table),
            "{table} missing from the backup"
        );
    }

    let url = std::env::var("DATABASE_URL").unwrap();
    let scratch = acloud_core::testing::create_database(&url).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let other = Cloud::open(&CloudConfig {
        database_url: scratch.url.clone(),
        data: data.path().to_path_buf(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .unwrap();
    other.backups.restore(dir.path(), KEY).await.unwrap();

    for table in &tables {
        let sql = format!(
            "SELECT COALESCE(string_agg(j, E'\\n' ORDER BY j), '') FROM (SELECT row_to_json(t)::text AS j FROM \"{table}\" t) x"
        );
        let left: String = sqlx::query(&sql).fetch_one(&s.db).await.unwrap().get(0);
        let right: String = sqlx::query(&sql).fetch_one(&other.db).await.unwrap().get(0);
        assert_eq!(left, right, "{table}");
    }
    let restored = other
        .chat
        .timeline(
            &room,
            bob,
            acloud_core::chat::Direction::Forward,
            None,
            None,
            50,
        )
        .await
        .unwrap();
    assert!(bodies(&restored.events).contains(&"persist me".to_owned()));
    assert_eq!(
        other.chat.max_stream_pos().await.unwrap(),
        s.cloud.chat.max_stream_pos().await.unwrap()
    );
    let restored_media = other.chat.media(&media.media_id).await.unwrap();
    assert_eq!(restored_media.size, 11);
    let mut stream = other.chat.read_media(&restored_media, 0, 11).await.unwrap();
    let mut read = Vec::new();
    while let Some(chunk) = futures_util::StreamExt::next(&mut stream).await {
        read.extend_from_slice(&chunk.unwrap());
    }
    assert_eq!(read, b"media bytes");
    let mut tx = other.chat.lock_room(&room).await.unwrap();
    let next = event(
        tx.head(),
        "m.room.message",
        None,
        &mxid("ann"),
        json!({"body": "after restore"}),
    );
    let appended = tx.insert(next).await.unwrap();
    tx.commit().await.unwrap();
    assert!(appended.stream_pos > said.stream_pos);
    assert!(appended.depth > said.depth);
}

#[sqlx::test]
async fn login_tokens_are_single_use_and_expire(db: PgPool) {
    let s = setup(db).await;
    let alice = user(&s, "alice").await;
    let token = s.cloud.chat.issue_login_token(alice, 60).await.unwrap();
    assert_eq!(
        s.cloud.chat.redeem_login_token(&token).await.unwrap(),
        alice
    );
    assert!(matches!(
        s.cloud.chat.redeem_login_token(&token).await,
        Err(Error::Unauthorized)
    ));
    let late = s.cloud.chat.issue_login_token(alice, 1).await.unwrap();
    sqlx::query("UPDATE chat_login_tokens SET expires_at = 0")
        .execute(&s.db)
        .await
        .unwrap();
    assert!(s.cloud.chat.redeem_login_token(&late).await.is_err());
}

#[sqlx::test]
async fn usernames_resolve_in_both_directions(db: PgPool) {
    let s = setup(db).await;
    let alice = user(&s, "alice").await;
    let names = s.cloud.chat.usernames(&[alice]).await.unwrap();
    assert_eq!(names, vec![(alice, "alice".to_owned())]);
    let ids = s
        .cloud
        .chat
        .user_ids_of(&["alice".to_owned()])
        .await
        .unwrap();
    assert_eq!(ids, vec![(alice, "alice".to_owned())]);
}

#[sqlx::test]
async fn blocking_hides_people_in_both_directions(db: PgPool) {
    let s = setup(db).await;
    let alice = user(&s, "alice").await;
    let bob = user(&s, "bob").await;
    let carol = user(&s, "carol").await;
    assert!(!s.cloud.chat.is_blocked_between(alice, bob).await.unwrap());
    s.cloud.chat.block_user(alice, bob).await.unwrap();
    assert!(s.cloud.chat.is_blocked_between(bob, alice).await.unwrap());
    let seen: Vec<String> = s
        .cloud
        .chat
        .search_people(bob, "", 10)
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.1)
        .collect();
    assert_eq!(seen, vec!["carol".to_owned()]);
    s.cloud.chat.unblock_user(alice, bob).await.unwrap();
    assert!(!s.cloud.chat.is_blocked_between(alice, bob).await.unwrap());
    let _ = carol;
}
