use acloud_core::collections::Role;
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

async fn fill_domains(w: &World, alice: i64) {
    put_event(w, alice, "open", &format!("{CANARY} Termin"), "").await;
    put_event(
        w,
        alice,
        "priv",
        &format!("{CANARY} privat"),
        "CLASS:PRIVATE\r\n",
    )
    .await;
    put_event(
        w,
        alice,
        "conf",
        &format!("{CANARY} vertraulich"),
        "CLASS:CONFIDENTIAL\r\n",
    )
    .await;
    put_card(w, alice, "c1", &format!("{CANARY} Kontakt")).await;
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
    fill_domains(&w, alice).await;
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
async fn the_owner_finds_every_kind(db: PgPool) {
    let s = scene(db).await;
    let answer = find(&s.w, s.alice, CANARY).await;
    let kinds: Vec<&str> = answer.groups.iter().map(|g| g.kind.name()).collect();
    for expected in ["file", "event", "contact"] {
        assert!(kinds.contains(&expected), "{expected} missing in {kinds:?}");
    }
    let found = titles(&answer).join("|").to_lowercase();
    assert!(found.contains("termin") && found.contains("privat"));
    assert!(found.contains("vertraulich"));
}

#[sqlx::test]
async fn a_stranger_never_sees_a_hit_title_snippet_or_count(db: PgPool) {
    let s = scene(db).await;
    for query in [
        CANARY,
        "zebrakanarie-notes",
        "secret plan",
        "Termin",
        "von:alice zebrakanarie",
        "typ:kontakt",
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

#[sqlx::test]
async fn shared_calendars_show_public_events_only(db: PgPool) {
    let s = scene(db).await;
    s.w.cloud
        .collections
        .share_with_user(
            s.alice,
            acloud_core::collections::Kind::Calendar,
            "personal",
            s.bob,
            Role::View,
        )
        .await
        .unwrap();
    let found = titles(&find(&s.w, s.bob, CANARY).await);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("Termin"));
    s.w.cloud
        .collections
        .share_with_user(
            s.alice,
            acloud_core::collections::Kind::Calendar,
            "personal",
            s.eve,
            Role::Busy,
        )
        .await
        .unwrap();
    assert!(hits(&find(&s.w, s.eve, CANARY).await).is_empty());
}
