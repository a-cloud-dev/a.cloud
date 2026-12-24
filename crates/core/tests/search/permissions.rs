use sqlx::PgPool;

use crate::kit::*;

const CANARY: &str = "zebrakanarie";

struct Scene {
    w: World,
    alice: i64,
    bob: i64,
    eve: i64,
    docs: i64,
}

async fn scene(db: PgPool) -> Scene {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let bob = user(&w, "bob").await;
    let eve = user(&w, "eve").await;
    let root = root_id(&w, alice).await;
    let docs = dir(&w, alice, root, "Docs").await.node.id;
    file(
        &w,
        alice,
        docs,
        &format!("{CANARY}-notes.txt"),
        &format!("the {CANARY} secret plan"),
    )
    .await;
    index(&w).await;
    Scene {
        w,
        alice,
        bob,
        eve,
        docs,
    }
}

fn assert_blind(answer: &acloud_core::search::Answer) {
    let json = serde_json::to_string(answer).unwrap().to_lowercase();
    assert!(!json.contains("kanarie"), "leaked: {json}");
    assert!(hits(answer).is_empty());
    assert!(answer.facets.kinds.is_empty());
    assert!(answer.facets.people.is_empty());
}

#[sqlx::test]
async fn the_owner_finds_the_file(db: PgPool) {
    let s = scene(db).await;
    let answer = find(&s.w, s.alice, CANARY).await;
    let kinds: Vec<&str> = answer.groups.iter().map(|g| g.kind.name()).collect();
    assert_eq!(kinds, ["file"]);
}

#[sqlx::test]
async fn a_stranger_never_sees_a_hit_title_snippet_or_count(db: PgPool) {
    let s = scene(db).await;
    for query in [
        CANARY,
        "zebrakanarie-notes",
        "secret plan",
        "von:alice zebrakanarie",
        "typ:datei",
    ] {
        assert_blind(&find(&s.w, s.eve, query).await);
        assert_blind(&instant(&s.w, s.eve, query).await);
    }
}

#[sqlx::test]
async fn a_shared_folder_shows_its_files_and_nothing_else(db: PgPool) {
    let s = scene(db).await;
    share_with(
        &s.w,
        s.alice,
        s.docs,
        s.bob,
        acloud_core::files::Permissions::READ,
    )
    .await;
    let answer = find(&s.w, s.bob, CANARY).await;
    let kinds: Vec<&str> = answer.groups.iter().map(|g| g.kind.name()).collect();
    assert_eq!(kinds, ["file"]);
    assert!(answer.groups[0].hits[0].snippet.is_some());
}
