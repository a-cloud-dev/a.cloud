use crate::common::*;
use acloud_core::backup::AppKey;
use acloud_core::chat::{Membership, NewDevice};
use acloud_core::users::UserUpdate;
use acloud_core::{Cloud, CloudConfig};
use serde_json::json;
use sqlx::{PgPool, Row};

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
async fn disabling_an_account_kills_its_devices_at_once(db: PgPool) {
    let s = setup(db).await;
    admin(&s).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    let (_, token) = with_chat_footprint(&s, bob).await;
    let (_, other) = with_chat_footprint(&s, ann).await;
    assert!(
        s.cloud
            .chat
            .authenticate_device(&token)
            .await
            .unwrap()
            .is_some()
    );

    let current = s.cloud.users.find(bob).await.unwrap();
    s.cloud
        .users
        .update(
            bob,
            &UserUpdate {
                display_name: current.display_name,
                email: None,
                is_admin: false,
                is_disabled: true,
                quota_bytes: None,
            },
        )
        .await
        .unwrap();

    assert!(
        s.cloud
            .chat
            .authenticate_device(&token)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        s.cloud
            .chat
            .authenticate_device(&other)
            .await
            .unwrap()
            .is_some()
    );
    assert!(s.cloud.chat.devices(bob).await.unwrap().is_empty());
}

#[sqlx::test]
async fn a_disabled_account_loses_devices_keys_and_queues_but_not_other_peoples_data(db: PgPool) {
    let s = setup(db).await;
    admin(&s).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    with_chat_footprint(&s, bob).await;
    with_chat_footprint(&s, ann).await;
    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(bob)
        .execute(&s.db)
        .await
        .unwrap();
    for table in [
        "chat_devices",
        "chat_device_keys",
        "chat_one_time_keys",
        "chat_to_device",
    ] {
        let mine: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE user_id = $1"))
                .bind(bob)
                .fetch_one(&s.db)
                .await
                .unwrap();
        assert_eq!(mine, 0, "{table}");
        let theirs: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE user_id = $1"))
                .bind(ann)
                .fetch_one(&s.db)
                .await
                .unwrap();
        assert!(theirs >= 1, "{table}");
    }
    sqlx::query("UPDATE users SET is_disabled = FALSE WHERE id = $1")
        .bind(bob)
        .execute(&s.db)
        .await
        .unwrap();
    assert!(s.cloud.chat.devices(bob).await.unwrap().is_empty());
}

#[sqlx::test]
async fn deleting_an_account_wipes_memberships_keys_and_queues(db: PgPool) {
    let s = setup(db).await;
    admin(&s).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    let room = create_room(&s, "r", ("ann", ann)).await;
    change_member(&s, &room, "bob", ("bob", bob), Membership::Join).await;
    let said = say(&s, &room, "bob", "hello from bob").await;
    with_chat_footprint(&s, bob).await;
    s.cloud
        .chat
        .set_receipt(&room, bob, "m.read", None, &said.event_id, 5)
        .await
        .unwrap();
    let events_before = count(&s, "chat_events").await;

    s.cloud.users.delete(bob).await.unwrap();

    for table in [
        "chat_devices",
        "chat_device_keys",
        "chat_one_time_keys",
        "chat_to_device",
        "chat_cross_signing_keys",
        "chat_key_backup_versions",
        "chat_account_data",
        "chat_memberships",
        "chat_visibility_spans",
        "chat_receipts",
        "chat_notifications",
    ] {
        let mine: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE user_id = $1"))
                .bind(bob)
                .fetch_one(&s.db)
                .await
                .unwrap_or(0);
        assert_eq!(mine, 0, "{table}");
    }
    assert_eq!(count(&s, "chat_events").await, events_before);
    assert_eq!(count(&s, "chat_key_backup_keys").await, 0);
    let ann_view = s
        .cloud
        .chat
        .members(&room, ann, Some(Membership::Join))
        .await
        .unwrap();
    assert_eq!(ann_view.len(), 2);
    assert!(
        s.cloud
            .chat
            .rooms_of_user(bob, None, 10, 0)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        s.cloud
            .chat
            .member_user_ids(&room, Membership::Join)
            .await
            .unwrap(),
        vec![ann]
    );
    let changes = s.cloud.chat.device_list_changes(0, None).await.unwrap();
    assert!(changes.contains(&bob));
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
    assert_eq!(tables.len(), 29);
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
