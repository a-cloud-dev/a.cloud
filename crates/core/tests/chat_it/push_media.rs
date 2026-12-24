use acloud_core::Error;
use acloud_core::chat::{NewPusher, PushRule};
use bytes::Bytes;
use serde_json::json;
use sqlx::PgPool;

use crate::common::*;

#[sqlx::test]
async fn pushers_belong_to_one_user_per_pushkey_and_are_capped(db: PgPool) {
    let s = setup(db).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    let chat = &s.cloud.chat;
    let pusher = |key: &str| NewPusher {
        app_id: "app".to_owned(),
        pushkey: key.to_owned(),
        kind: "http".to_owned(),
        app_display_name: "App".to_owned(),
        device_display_name: "Phone".to_owned(),
        profile_tag: None,
        lang: "en".to_owned(),
        data: json!({"url": "https://push.example/_matrix/push/v1/notify", "format": "event_id_only"}),
        device_id: None,
    };
    chat.set_pusher(ann, &pusher("k1")).await.unwrap();
    chat.set_pusher(bob, &pusher("k1")).await.unwrap();
    assert!(chat.pushers(ann).await.unwrap().is_empty());
    assert_eq!(chat.pushers(bob).await.unwrap().len(), 1);
    assert_eq!(
        chat.pushers(bob).await.unwrap()[0].data["format"],
        "event_id_only"
    );
    chat.remove_pusher(bob, "app", "k1").await.unwrap();
    for index in 0..20 {
        chat.set_pusher(ann, &pusher(&format!("p{index}")))
            .await
            .unwrap();
    }
    assert!(matches!(
        chat.set_pusher(ann, &pusher("one-too-many")).await,
        Err(Error::Throttled)
    ));
    chat.set_pusher(ann, &pusher("p3")).await.unwrap();
}

#[sqlx::test]
async fn push_rules_keep_their_order(db: PgPool) {
    let s = setup(db).await;
    let ann = user(&s, "ann").await;
    let chat = &s.cloud.chat;
    let rule = |id: &str| PushRule {
        kind: "override".to_owned(),
        rule_id: id.to_owned(),
        is_enabled: true,
        is_default: false,
        conditions: json!([]),
        actions: json!(["notify"]),
        pattern: None,
    };
    chat.put_push_rule(ann, &rule("a"), None, None)
        .await
        .unwrap();
    chat.put_push_rule(ann, &rule("b"), None, None)
        .await
        .unwrap();
    chat.put_push_rule(ann, &rule("c"), Some("a"), None)
        .await
        .unwrap();
    chat.put_push_rule(ann, &rule("d"), None, Some("b"))
        .await
        .unwrap();
    let ids = |rules: Vec<PushRule>| rules.into_iter().map(|r| r.rule_id).collect::<Vec<_>>();
    assert_eq!(
        ids(chat.push_rules(ann).await.unwrap()),
        vec!["b", "d", "c", "a"]
    );
    chat.set_push_rule_enabled(ann, "override", "d", false)
        .await
        .unwrap();
    assert!(!chat.push_rules(ann).await.unwrap()[1].is_enabled);
    chat.delete_push_rule(ann, "override", "d").await.unwrap();
    assert!(matches!(
        chat.delete_push_rule(ann, "override", "d").await,
        Err(Error::NotFound)
    ));
    let mut bad = rule("x");
    bad.kind = "nonsense".to_owned();
    assert!(chat.put_push_rule(ann, &bad, None, None).await.is_err());
}

#[sqlx::test]
async fn media_keeps_its_blob_alive_until_the_row_goes(db: PgPool) {
    let s = setup(db).await;
    let ann = user(&s, "ann").await;
    let chat = &s.cloud.chat;
    let body = Bytes::from_static(b"not really a png");
    let media = chat
        .store_media(
            ann,
            "image/png",
            Some("a.png"),
            futures_util::stream::iter([Ok::<_, std::io::Error>(body.clone())]),
            Some(1024),
        )
        .await
        .unwrap();
    assert_eq!(media.size, 16);
    let dead = |db: PgPool, blob: String| async move {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM dead_blobs WHERE blob = $1")
            .bind(blob)
            .fetch_one(&db)
            .await
            .unwrap()
    };
    assert_eq!(dead(s.db.clone(), media.blob.clone()).await, 0);
    let again = chat
        .store_media(
            ann,
            "image/png",
            None,
            futures_util::stream::iter([Ok::<_, std::io::Error>(body.clone())]),
            None,
        )
        .await
        .unwrap();
    assert_eq!(again.blob, media.blob);
    assert_eq!(dead(s.db.clone(), media.blob.clone()).await, 0);
    assert_eq!(
        chat.media(&media.media_id).await.unwrap().content_type,
        "image/png"
    );
    assert_eq!(chat.media_bytes_of(ann).await.unwrap(), 32);

    use futures_util::StreamExt;
    let mut stream = chat.read_media(&media, 0, 16).await.unwrap();
    let mut read = Vec::new();
    while let Some(chunk) = stream.next().await {
        read.extend_from_slice(&chunk.unwrap());
    }
    assert_eq!(read, body.to_vec());

    chat.delete_media(&media.media_id).await.unwrap();
    assert_eq!(dead(s.db.clone(), media.blob.clone()).await, 0);
    chat.delete_media(&again.media_id).await.unwrap();
    assert_eq!(dead(s.db.clone(), media.blob.clone()).await, 1);
    assert!(matches!(
        chat.media(&media.media_id).await,
        Err(Error::NotFound)
    ));

    let too_big = chat
        .store_media(
            ann,
            "image/png",
            None,
            futures_util::stream::iter([Ok::<_, std::io::Error>(body)]),
            Some(4),
        )
        .await;
    assert!(too_big.is_err());
}

#[sqlx::test]
async fn a_mention_reaches_the_bell_unless_chat_is_muted(db: PgPool) {
    use acloud_core::chat::Membership;
    use acloud_core::chat::Notification;

    let s = setup(db).await;
    let ann = user(&s, "ann").await;
    let bob = user(&s, "bob").await;
    let room = create_room(&s, "team", ("ann", ann)).await;
    append(&s, &room, |head| {
        member_event(head, "bob", "bob", bob, Membership::Join)
    })
    .await;
    let mention = |text: &str| {
        let text = text.to_owned();
        let room = room.clone();
        let s = &s;
        async move {
            append(s, &room, |head| {
                let mut new = event(
                    head,
                    "m.room.message",
                    None,
                    &mxid("ann"),
                    json!({"msgtype": "m.text", "body": text}),
                );
                new.notifications = vec![Notification {
                    user_id: bob,
                    highlight: true,
                    thread_id: String::new(),
                }];
                new
            })
            .await
        }
    };

    mention("@bob first").await;
    let seen = s.cloud.notifications.list(bob, 10, None).await.unwrap();
    assert_eq!(
        (seen.len(), seen[0].app.as_str(), seen[0].kind.as_str()),
        (1, "chat", "mention")
    );
    assert!(seen[0].title.contains("first"));

    s.cloud
        .notifications
        .set_enabled(bob, "chat", false)
        .await
        .unwrap();
    mention("@bob second").await;
    assert_eq!(
        s.cloud
            .notifications
            .list(bob, 10, None)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        s.cloud
            .notifications
            .list(ann, 10, None)
            .await
            .unwrap()
            .is_empty()
    );
}
