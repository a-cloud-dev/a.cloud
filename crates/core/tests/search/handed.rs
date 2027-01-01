use acloud_core::iam::By;
use acloud_core::testing::leaving::hand_all_but_arrive;
use acloud_core::users::deletion::Fate;
use sqlx::PgPool;

use crate::kit::*;

const MORE_THAN_TWO_ROUNDS_READ: i64 = 1300;
const WORD: &str = "quartalsbericht";
const HIDDEN: &str =
    "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, blob, etag, mtime, created_at)
    SELECT owner_id, id, $3 || ' ' || g::text, FALSE, 'application/octet-stream', repeat('a', 64), 'e', 4000000000, 0
    FROM nodes, generate_series(1, $2) AS g WHERE id = $1";

#[sqlx::test]
async fn files_on_their_way_take_no_place_among_the_hits_of_their_receiver(db: PgPool) {
    let w = world(db);
    admin(&w, "root").await;
    let taker = user(&w, "taker").await;
    let leaver = user(&w, "leaver").await;
    let theirs = root_id(&w, leaver).await;
    let secret = dir(&w, leaver, theirs, "secret").await.node.id;
    let own = root_id(&w, taker).await;
    let name = format!("ein langer Name mit {WORD} darin.txt");
    file(&w, taker, own, &name, "kurz").await;
    let to_taker = Fate::ToUser(taker);
    let users = &w.cloud.users;
    let begun = users.begin_hand_over(&By::System("test"), leaver, to_taker);
    begun.await.unwrap();
    hand_all_but_arrive(&w.cloud, leaver).await.unwrap();
    sqlx::query(HIDDEN)
        .bind(secret)
        .bind(MORE_THAN_TWO_ROUNDS_READ)
        .bind(WORD)
        .execute(&w.db)
        .await
        .unwrap();
    index(&w).await;

    for answer in [find(&w, taker, WORD).await, instant(&w, taker, WORD).await] {
        assert_eq!(titles(&answer), [name.as_str()]);
    }
    users.steps().finish(leaver).await.unwrap();
    index(&w).await;

    assert!(titles(&find(&w, taker, WORD).await).len() > 1);
}
