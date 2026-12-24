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
