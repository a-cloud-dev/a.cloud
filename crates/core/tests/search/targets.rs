use acloud_core::mail::{AppendOptions, Role};
use acloud_core::search::{Mode, Target};
use sqlx::PgPool;

use crate::chat_common as chat;
use crate::kit::*;

#[sqlx::test]
async fn file_hits_name_where_to_open_them(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    let folder = dir(&w, alice, root, "Docs").await.node.id;
    let note = file(&w, alice, folder, "targetnote.txt", "targetword body")
        .await
        .node
        .id;
    index(&w).await;
    let answer = find(&w, alice, "targetword").await;
    let found = hits(&answer);
    let file_hit = found.iter().find(|h| h.kind.name() == "file").unwrap();
    assert_eq!(file_hit.id, note);
    assert_eq!(
        file_hit.target,
        Target::File {
            parent: Some(folder),
            folder: false
        }
    );
}

#[sqlx::test]
async fn mail_hits_open_the_thread_in_a_mailbox_of_the_owner(db: PgPool) {
    let w = world(db);
    let bob = user(&w, "bob").await;
    let inbox = w
        .cloud
        .mail
        .mailbox_by_role(bob, Role::Inbox)
        .await
        .unwrap()
        .id;
    let raw = bytes::Bytes::from(
        "From: Ann <ann@sender.example>\r\nTo: bob@here.example\r\nSubject: Opening\r\nMessage-ID: <t1@test.example>\r\nDate: Mon, 14 Dec 2026 10:00:00 +0000\r\n\r\nopeningword in the body\r\n",
    );
    w.cloud
        .mail
        .append(bob, inbox, raw, AppendOptions::default())
        .await
        .unwrap();
    w.cloud.search.index_now().await.unwrap();
    let answer = w
        .cloud
        .search
        .search(&request(bob, "openingword", Mode::Full))
        .await
        .unwrap();
    let hit = hits(&answer)[0];
    let thread: i64 = sqlx::query_scalar("SELECT thread_id FROM mail_messages WHERE id = $1")
        .bind(hit.id)
        .fetch_one(&w.db)
        .await
        .unwrap();
    let mailbox_name: String = sqlx::query_scalar("SELECT name FROM mail_mailboxes WHERE id = $1")
        .bind(inbox)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert!(!mailbox_name.is_empty());
    assert_eq!(
        hit.target,
        Target::Mail {
            mailbox: inbox,
            thread,
            mailbox_name: mailbox_name.clone()
        }
    );
}

#[sqlx::test]
async fn chat_hits_name_their_room_and_only_for_members(db: PgPool) {
    let s = chat::setup(db).await;
    let ann = chat::user(&s, "ann").await;
    let carol = chat::user(&s, "carol").await;
    let room = chat::create_room(&s, "t", ("ann", ann)).await;
    chat::set_state(
        &s,
        &room,
        "ann",
        "m.room.name",
        serde_json::json!({"name": "Planungsraum"}),
    )
    .await;
    chat::say(&s, &room, "ann", "roomword hello there").await;
    s.cloud.search.index_now().await.unwrap();
    let ask = |user| request(user, "roomword", Mode::Full);
    let mine = s.cloud.search.search(&ask(ann)).await.unwrap();
    assert_eq!(
        hits(&mine)[0].target,
        Target::Chat {
            room: room.clone(),
            room_name: Some("Planungsraum".to_owned())
        }
    );
    let theirs = s.cloud.search.search(&ask(carol)).await.unwrap();
    assert!(hits(&theirs).is_empty());
    assert!(!serde_json::to_string(&theirs).unwrap().contains(&room));
}
