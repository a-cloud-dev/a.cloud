use acloud_core::chat::Membership;
use acloud_core::search::Mode;
use serde_json::json;
use sqlx::PgPool;

use crate::chat_common as chat;
use crate::kit::{hits, request, titles};

async fn ask(cloud: &acloud_core::Cloud, user: i64, query: &str) -> acloud_core::search::Answer {
    cloud
        .search
        .search(&request(user, query, Mode::Full))
        .await
        .unwrap()
}

#[sqlx::test]
async fn chat_follows_joined_history_visibility_and_leaving_hides_it(db: PgPool) {
    let s = chat::setup(db).await;
    let ann = chat::user(&s, "ann").await;
    let bob = chat::user(&s, "bob").await;
    let carol = chat::user(&s, "carol").await;
    let room = chat::create_room(&s, "r", ("ann", ann)).await;
    chat::say(&s, &room, "ann", "zebrachat before bob came").await;
    chat::change_member(&s, &room, "ann", ("bob", bob), Membership::Invite).await;
    chat::say(&s, &room, "ann", "zebrachat while bob is invited").await;
    chat::change_member(&s, &room, "bob", ("bob", bob), Membership::Join).await;
    chat::say(&s, &room, "bob", "zebrachat bob is here").await;
    s.cloud.search.index_now().await.unwrap();
    let bobs = ask(&s.cloud, bob, "zebrachat").await;
    assert_eq!(titles(&bobs), ["zebrachat bob is here"]);
    assert_eq!(hits(&ask(&s.cloud, ann, "zebrachat").await).len(), 3);
    assert!(hits(&ask(&s.cloud, carol, "zebrachat").await).is_empty());
    chat::change_member(&s, &room, "bob", ("bob", bob), Membership::Leave).await;
    assert!(hits(&ask(&s.cloud, bob, "zebrachat").await).is_empty());
}

#[sqlx::test]
async fn an_encrypted_room_is_purged_and_never_indexed_again(db: PgPool) {
    let s = chat::setup(db).await;
    let ann = chat::user(&s, "ann").await;
    let room = chat::create_room(&s, "e", ("ann", ann)).await;
    chat::say(&s, &room, "ann", "zebraplain before encryption").await;
    s.cloud.search.index_now().await.unwrap();
    assert_eq!(hits(&ask(&s.cloud, ann, "zebraplain").await).len(), 1);
    chat::set_state(
        &s,
        &room,
        "ann",
        "m.room.encryption",
        json!({"algorithm": "m.megolm.v1.aes-sha2"}),
    )
    .await;
    assert!(hits(&ask(&s.cloud, ann, "zebraplain").await).is_empty());
    chat::say(&s, &room, "ann", "zebracipher after encryption").await;
    s.cloud.search.index_now().await.unwrap();
    let docs: i64 = sqlx::query_scalar("SELECT count(*) FROM search_doc WHERE kind = 5")
        .fetch_one(&s.db)
        .await
        .unwrap();
    assert_eq!(docs, 0);
    assert!(hits(&ask(&s.cloud, ann, "zebracipher").await).is_empty());
}

#[sqlx::test]
async fn edits_replace_the_text_and_redactions_remove_it(db: PgPool) {
    let s = chat::setup(db).await;
    let ann = chat::user(&s, "ann").await;
    let room = chat::create_room(&s, "x", ("ann", ann)).await;
    let first = chat::say(&s, &room, "ann", "quasar wording").await;
    s.cloud.search.index_now().await.unwrap();
    let original: String =
        sqlx::query_scalar("SELECT event_id FROM chat_events WHERE stream_pos = $1")
            .bind(first.stream_pos)
            .fetch_one(&s.db)
            .await
            .unwrap();
    chat::append(&s, &room, |head| {
        chat::event(
            head,
            "m.room.message",
            None,
            &chat::mxid("ann"),
            json!({"msgtype": "m.text", "body": "* edit", "m.new_content": {"msgtype": "m.text", "body": "tundra wording"},
                   "m.relates_to": {"rel_type": "m.replace", "event_id": original}}),
        )
    })
    .await;
    s.cloud.search.index_now().await.unwrap();
    assert!(hits(&ask(&s.cloud, ann, "quasar").await).is_empty());
    assert_eq!(hits(&ask(&s.cloud, ann, "tundra").await).len(), 1);
    sqlx::query("UPDATE chat_events SET redacted_by = '$redaction' WHERE stream_pos = $1")
        .bind(first.stream_pos)
        .execute(&s.db)
        .await
        .unwrap();
    s.cloud.search.index_now().await.unwrap();
    assert!(hits(&ask(&s.cloud, ann, "tundra").await).is_empty());
}
