use std::sync::Arc;

use acloud_core::capabilities::{
    CallBlobs, Capabilities, CapabilityError, ChatContent, ChatMembershipChange, ChatMessage,
    ChatNotify, ChatPosition, ChatSettings, Invocation, Principal,
};
use acloud_core::testing::reserve_room_key;
use acloud_matrix::Matrix;
use sqlx::PgPool;

use crate::common::{Harness, config};

struct Port {
    harness: Harness,
    capabilities: Capabilities,
    ann: i64,
    ben: i64,
    cleo: i64,
}

fn of(user: i64) -> Invocation {
    Invocation {
        scope: "main".into(),
        generation: 1,
        tenant: "main".into(),
        plugin: "chat".into(),
        digest: "test".into(),
        principal: Principal::User(user),
    }
}

fn words(room: &str, text: &str, key: &str) -> ChatMessage {
    ChatMessage {
        room: room.to_owned(),
        content: ChatContent::Text(text.to_owned()),
        thread: None,
        reply_to: None,
        mentions: Vec::new(),
        key: key.to_owned(),
    }
}

async fn port(db: PgPool) -> Port {
    let harness = Harness::new(db).await;
    let server = Matrix::new(harness.cloud.clone(), config(None));
    let capabilities = Capabilities::new(harness.cloud.db.clone())
        .with_blobs(harness.cloud.blobs.clone())
        .with_chat(harness.cloud.chat.clone(), Some(Arc::new(server)));
    let (ann, ben, cleo) = (
        harness.member("ann").await,
        harness.member("ben").await,
        harness.member("cleo").await,
    );
    Port {
        harness,
        capabilities,
        ann,
        ben,
        cleo,
    }
}

impl Port {
    async fn team(&self) -> String {
        let room = self
            .capabilities
            .chat_create(
                &of(self.ann),
                "Team",
                &[self.ben.to_string()],
                false,
                "team",
            )
            .await
            .unwrap();
        self.capabilities
            .chat_join(&of(self.ben), &room)
            .await
            .unwrap();
        room
    }

    async fn say(&self, user: i64, message: ChatMessage) -> String {
        self.capabilities
            .chat_send(&of(user), &[message], &CallBlobs::default())
            .await
            .unwrap()
            .remove(0)
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn messages_are_sent_once_edited_answered_reacted_to_and_redacted(db: PgPool) {
    let port = port(db).await;
    let room = port.team().await;
    let chat = &port.capabilities;

    let first = port.say(port.ann, words(&room, "Soup at noon?", "a")).await;
    let again = port.say(port.ann, words(&room, "Soup at noon?", "a")).await;
    let mut answer = words(&room, "Yes", "b");
    answer.thread = Some(first.clone());
    port.say(port.ben, answer).await;
    chat.chat_edit(&of(port.ann), &room, &first, "Soup at one?", "c")
        .await
        .unwrap();
    let like = chat
        .chat_react(&of(port.ben), &room, &first, "+1", "d")
        .await
        .unwrap();
    let foreign = chat
        .chat_edit(&of(port.ben), &room, &first, "no", "e")
        .await;

    assert_eq!(first, again);
    assert_eq!(foreign, Err(CapabilityError::Denied));
    let shown = chat
        .chat_events(&of(port.ben), std::slice::from_ref(&first))
        .await
        .unwrap()
        .remove(0);
    assert!(shown.content.unwrap().contains("Soup at one?"));
    assert_eq!((shown.is_edited, shown.replies), (true, 1));
    assert_eq!(shown.reactions[0].own.as_deref(), Some(like.as_str()));

    chat.chat_redact(&of(port.ann), &room, &first, "f")
        .await
        .unwrap();
    let gone = chat
        .chat_events(&of(port.ben), std::slice::from_ref(&first))
        .await
        .unwrap()
        .remove(0);
    assert!(gone.is_redacted && gone.content.is_none());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn rooms_are_made_once_managed_and_closed_to_others(db: PgPool) {
    let port = port(db).await;
    let room = port.team().await;
    let chat = &port.capabilities;
    let (ann, ben, cleo) = (of(port.ann), of(port.ben), of(port.cleo));
    let ben_id = port.ben.to_string();

    let repeated = chat
        .chat_create(&ann, "Team", std::slice::from_ref(&ben_id), false, "team")
        .await
        .unwrap();
    let direct = chat
        .chat_create(&ann, "", std::slice::from_ref(&ben_id), true, "dm")
        .await
        .unwrap();
    let direct_again = chat
        .chat_create(&ann, "", std::slice::from_ref(&ben_id), true, "dm2")
        .await
        .unwrap();
    assert_eq!((repeated, direct_again), (room.clone(), direct));

    chat.chat_set_role(&ann, &room, &ben_id, 50).await.unwrap();
    let settings = ChatSettings {
        topic: Some("Food".into()),
        ..ChatSettings::default()
    };
    chat.chat_set_room(&ben, &room, &settings, &CallBlobs::default())
        .await
        .unwrap();
    chat.chat_set_notify(&ben, &room, ChatNotify::Mentions)
        .await
        .unwrap();
    chat.chat_set_typing(&ann, &room, true).await.unwrap();
    let details = chat.chat_room(&ben, &room).await.unwrap();
    assert_eq!(
        (details.room.name.as_str(), details.room.topic.as_str()),
        ("Team", "Food")
    );
    assert_eq!(details.notify, "mentions");
    assert_eq!(details.typing, [port.ann.to_string()]);
    assert!(details.can_manage && details.can_send);

    assert_eq!(
        chat.chat_room(&cleo, &room).await.err(),
        Some(CapabilityError::NotFound)
    );
    assert!(chat.chat_join(&cleo, &room).await.is_err());
    chat.chat_change_membership(&ann, &room, &ben_id, ChatMembershipChange::Invite)
        .await
        .unwrap_err();
    chat.chat_leave(&ben, &room).await.unwrap();
    assert_eq!(
        chat.chat_send(&ben, &[words(&room, "late", "z")], &CallBlobs::default())
            .await,
        Err(CapabilityError::NotFound)
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_file_goes_to_members_only_and_an_encrypted_room_takes_no_text(db: PgPool) {
    let port = port(db).await;
    let room = port.team().await;
    let chat = &port.capabilities;
    let ann = of(port.ann);
    let mut call = CallBlobs::default();
    let mut upload = chat.start_upload("menu.csv", "text/csv").unwrap();
    upload.write(b"soup,3").await.unwrap();
    let blob = chat.finish_upload(&ann, upload, &mut call).await.unwrap();
    let mut message = words(&room, "", "file");
    message.content = ChatContent::File {
        blob: blob.id,
        caption: String::new(),
    };
    chat.chat_send(&ann, &[message], &call).await.unwrap();

    let timeline = chat
        .chat_timeline(&of(port.ben), &room, None, &ChatPosition::Newest, 1)
        .await
        .unwrap();
    let content: serde_json::Value =
        serde_json::from_str(timeline.events[0].content.as_deref().unwrap()).unwrap();
    let uri = content["url"].as_str().unwrap();
    let opened = chat
        .chat_open_media(&of(port.ben), uri, &mut CallBlobs::default())
        .await
        .unwrap();
    let hidden = chat
        .chat_open_media(&of(port.cleo), uri, &mut CallBlobs::default())
        .await;

    assert_eq!((opened.name.as_str(), opened.size), ("menu.csv", 6));
    assert_eq!(hidden.err(), Some(CapabilityError::NotFound));
    assert!(timeline.previous.is_some());

    let token = port.harness.login("ann").await;
    let encrypted = port.harness.dm(&token, "@cleo:chat.example").await;
    let refused = chat
        .chat_send(&ann, &[words(&encrypted, "hi", "x")], &call)
        .await;
    assert!(matches!(refused, Err(CapabilityError::Conflict(_))));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_room_reservation_left_by_a_crash_is_taken_over_after_a_minute(db: PgPool) {
    let port = port(db).await;
    let chat = &port.capabilities;
    let db = &port.harness.cloud.db;
    reserve_room_key(db, port.ann, "chat:lost", 120)
        .await
        .unwrap();
    reserve_room_key(db, port.ann, "chat:busy", 5)
        .await
        .unwrap();
    let ann = of(port.ann);

    let taken = chat.chat_create(&ann, "Team", &[], false, "lost").await;
    let busy = chat.chat_create(&ann, "Team", &[], false, "busy").await;

    assert!(taken.is_ok(), "{taken:?}");
    assert!(matches!(busy, Err(CapabilityError::Conflict(_))));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn mentions_and_invitations_name_each_person_and_refuse_a_stranger(db: PgPool) {
    let port = port(db).await;
    let room = port.team().await;
    let chat = &port.capabilities;
    let (ben, cleo) = (port.ben.to_string(), port.cleo.to_string());
    let mut hello = words(&room, "Hello both", "m");
    hello.mentions = vec![cleo.clone(), ben.clone()];
    let sent = port.say(port.ann, hello).await;

    let shown = chat.chat_events(&of(port.ben), &[sent]).await.unwrap();
    let content: serde_json::Value =
        serde_json::from_str(shown[0].content.as_deref().unwrap()).unwrap();
    assert_eq!(
        content["m.mentions"]["user_ids"],
        serde_json::json!(["@cleo:chat.example", "@ben:chat.example"])
    );
    let strangers = [cleo, "999999".to_owned()];
    let refused = chat
        .chat_create(&of(port.ann), "Three", &strangers, false, "three")
        .await;
    assert_eq!(refused, Err(CapabilityError::NotFound));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_file_as_large_as_an_upload_may_be_can_be_sent(db: PgPool) {
    let port = port(db).await;
    let room = port.team().await;
    let chat = &port.capabilities;
    let ann = of(port.ann);
    let mut call = CallBlobs::default();
    let mut upload = chat.start_upload("film.mp4", "video/mp4").unwrap();
    let part = vec![7_u8; 1024 * 1024];
    for _ in 0..101 {
        upload.write(&part).await.unwrap();
    }
    let blob = chat.finish_upload(&ann, upload, &mut call).await.unwrap();
    let mut message = words(&room, "", "film");
    message.content = ChatContent::File {
        blob: blob.id,
        caption: String::new(),
    };

    let sent = chat.chat_send(&ann, &[message], &call).await;

    assert!(sent.is_ok(), "{:?}", sent.err());
}
