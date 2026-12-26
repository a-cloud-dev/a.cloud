use std::sync::{Arc, Mutex};

use acloud_base::{Ctx, Error};
use acloud_core::agents::{NewAgentToken, READ};
use acloud_files::Permissions;
use acloud_files::shares::Grantee;
use acloud_search::{Among, DIMENSIONS, EmbedKind, Embedder, EmbeddingChange, Mode, Target};
use async_trait::async_trait;
use sqlx::PgPool;

use crate::kit::*;
use crate::statements::{count, taken};

const MODES: [Mode; 2] = [Mode::Instant, Mode::Full];

struct Deep {
    alice: i64,
    bob: i64,
    top: i64,
    middle: i64,
    leaf: i64,
}

async fn deep(w: &World) -> Deep {
    let alice = user(w, "alice").await;
    let bob = user(w, "bob").await;
    let root = root_id(w, alice).await;
    let top = dir(w, alice, root, "Kuendigungen").await.node.id;
    let middle = dir(w, alice, top, "Vorlagen").await.node.id;
    let below = dir(w, alice, middle, "Briefe").await.node.id;
    let leaf = file(w, alice, below, "muster.txt", "ein muster").await;
    index(w).await;
    Deep {
        alice,
        bob,
        top,
        middle,
        leaf: leaf.node.id,
    }
}

async fn group_of(w: &World, name: &str, members: &[i64]) -> i64 {
    let group = acloud_core::testing::groups::create(&w.cloud, name)
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&w.cloud, group.id, members)
        .await
        .unwrap();
    group.id
}

async fn paths(w: &World, ctx: &Ctx<'_>, query: &str, mode: Mode) -> Vec<String> {
    let asked = asked(query, mode);
    let found = w.cloud.search.find(ctx, &Among::EVERYTHING, &asked).await;
    let found = found.unwrap();
    let counted: usize = found.facets.kinds.iter().map(|kind| kind.count).sum();
    let shown = hits(&found);
    assert_eq!(counted, shown.len(), "{query}");
    shown.iter().map(|hit| hit.path.clone()).collect()
}

async fn finds_only(w: &World, ctx: &Ctx<'_>, path: &str, visible: &[&str], hidden: &[&str]) {
    for mode in MODES {
        assert_eq!(paths(w, ctx, "muster", mode).await, [path], "{mode:?}");
        for folder in visible {
            let query = format!("muster in:{folder}");
            assert_eq!(paths(w, ctx, &query, mode).await, [path], "{query}");
        }
        for folder in hidden {
            for query in [format!("muster in:{folder}"), format!("in:{folder}")] {
                assert!(paths(w, ctx, &query, mode).await.is_empty(), "{query}");
            }
        }
    }
}

#[sqlx::test]
async fn the_owner_reads_the_whole_path(db: PgPool) {
    let w = world(db);
    let s = deep(&w).await;
    let alice = Ctx::person(s.alice, &w.cloud.iam);
    let whole = "/Kuendigungen/Vorlagen/Briefe";

    finds_only(&w, &alice, whole, &["kuendig", "vorlagen/briefe"], &["x9"]).await;
}

#[sqlx::test]
async fn a_shared_file_names_no_folder_above_it(db: PgPool) {
    let w = world(db);
    let s = deep(&w).await;
    share_with(&w, s.alice, s.leaf, s.bob, Permissions::READ).await;
    let bob = Ctx::person(s.bob, &w.cloud.iam);

    let hidden = ["kuendig", "vorlagen", "briefe"];
    finds_only(&w, &bob, "", &["muster"], &hidden).await;

    let answer = find(&w, s.bob, "muster").await;
    let home = root_id(&w, s.bob).await;
    let at_home = Target::File {
        parent: Some(home),
        folder: false,
    };
    assert_eq!(hits(&answer)[0].target, at_home);
}

#[sqlx::test]
async fn below_a_shared_folder_the_path_begins_with_that_folder(db: PgPool) {
    let w = world(db);
    let s = deep(&w).await;
    share_with(&w, s.alice, s.middle, s.bob, Permissions::READ).await;
    let bob = Ctx::person(s.bob, &w.cloud.iam);

    let visible = ["vorlagen", "briefe"];
    let hidden = ["kuendig", "kuendigungen/vorlagen"];
    finds_only(&w, &bob, "/Vorlagen/Briefe", &visible, &hidden).await;
}

#[sqlx::test]
async fn an_agent_reads_the_path_from_the_folder_of_its_key(db: PgPool) {
    let w = world(db);
    let s = deep(&w).await;
    let new = NewAgentToken {
        name: "agent".to_owned(),
        scopes: READ,
        folder_ids: vec![s.middle],
        apps: Vec::new(),
        days: 30,
    };
    let (_, secret) = w.cloud.agents.issue(s.alice, new).await.unwrap();
    let key = w.cloud.agents.authenticate(&secret).await.unwrap().token_id;
    let agent = Ctx::agent(s.alice, Some(key), &w.cloud.iam);

    let visible = ["vorlagen", "briefe"];
    let hidden = ["kuendig", "kuendigungen/vorlagen"];
    finds_only(&w, &agent, "/Vorlagen/Briefe", &visible, &hidden).await;
}

#[sqlx::test]
async fn in_a_team_folder_the_path_begins_with_its_name(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let team = w.cloud.teams.create("Archiv", None).await.unwrap();
    let staff = group_of(&w, "staff", &[ann]).await;
    let member = w
        .cloud
        .teams
        .set_group(team.id, staff, Permissions::READ)
        .await;
    member.unwrap();
    let year = dir(&w, team.account_id, team.node_id, "Jahrgang").await;
    file(&w, team.account_id, year.node.id, "muster.txt", "muster").await;
    index(&w).await;
    let ann = Ctx::person(ann, &w.cloud.iam);

    finds_only(
        &w,
        &ann,
        "/Archiv/Jahrgang",
        &["archiv", "jahrgang"],
        &["x9"],
    )
    .await;
}

#[sqlx::test]
async fn an_own_folder_shared_with_the_own_group_keeps_its_whole_path(db: PgPool) {
    let w = world(db);
    let s = deep(&w).await;
    let family = group_of(&w, "family", &[s.alice, s.bob]).await;
    let given = Grantee::Group(family);
    w.cloud
        .shares()
        .create(s.alice, s.middle, given, terms(Permissions::READ))
        .await
        .unwrap();
    let alice = Ctx::person(s.alice, &w.cloud.iam);
    let whole = "/Kuendigungen/Vorlagen/Briefe";

    finds_only(&w, &alice, whole, &["kuendig"], &["x9"]).await;
}

#[sqlx::test]
async fn the_paths_cost_one_statement_more(db: PgPool) {
    let w = world(db);
    let s = deep(&w).await;
    share_with(&w, s.alice, s.middle, s.bob, Permissions::READ).await;

    for (mode, most) in [(Mode::Instant, 16), (Mode::Full, 20)] {
        let asked = asked("muster", mode);
        count();
        answered(&w, s.bob, &asked).await;
        let statements = taken();
        assert!((1..=most).contains(&statements), "{mode:?}: {statements}");
    }
}

#[derive(Default)]
struct Listening(Mutex<Vec<String>>);

#[async_trait]
impl Embedder for Listening {
    async fn embed(&self, _: &str, _: EmbedKind, texts: &[String]) -> Result<Vec<Vec<f32>>, Error> {
        self.0.lock().unwrap().extend_from_slice(texts);
        Ok(texts.iter().map(|_| vec![0.5; DIMENSIONS]).collect())
    }
}

#[sqlx::test]
async fn no_folder_name_goes_into_the_meaning_of_a_file(db: PgPool) {
    let w = world(db);
    if !has_vectors(&w).await {
        return;
    }
    let chief = admin(&w, "chief").await;
    let heard = Arc::new(Listening::default());
    w.cloud.search.use_embedder(heard.clone());
    let change = EmbeddingChange {
        enabled: true,
        model: "listening-1".to_owned(),
        ..EmbeddingChange::default()
    };
    configure(&w, chief, &change).await.unwrap();

    deep(&w).await;

    let texts = heard.0.lock().unwrap().join("\n");
    assert!(texts.contains("ein muster"), "{texts}");
    assert!(!texts.contains("Kuendigungen"), "{texts}");
}
