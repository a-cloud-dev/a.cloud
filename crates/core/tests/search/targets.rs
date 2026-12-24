use acloud_core::search::Target;
use sqlx::PgPool;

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
