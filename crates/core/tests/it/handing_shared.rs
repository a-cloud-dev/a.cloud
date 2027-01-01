use std::collections::BTreeSet;

use acloud_core::home::{Reader, Waiting};
use acloud_core::testing::filing::Target;
use acloud_core::testing::leaving::hand_all_but_arrive;
use acloud_core::testing::{groups, history};
use acloud_core::users::deletion::Fate;
use acloud_files::shares::{Grantee, Share};
use acloud_files::{Entry, Permissions};
use sqlx::PgPool;

use crate::common::*;
use crate::handing_over::{all_adds_up, begun};
use crate::leaving::{Tree, administrator, count, small_steps, tree_of};

const MORE_THAN_A_SEARCH_LOOKS_AT: i64 = 2100;
const SECRET_NOTES: &str = "INSERT INTO nodes
    (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
    SELECT owner_id, id, 'note ' || g, FALSE, 1, 'text/plain', repeat('a', 64), 'e', 4000000000 + g, 0
    FROM nodes, generate_series(1, $2) AS g WHERE id = $1";

struct Given {
    w: World,
    taker: i64,
    mate: i64,
    tree: Tree,
    secret: i64,
}

async fn given(db: PgPool) -> Given {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let mate = user(&w, "mate").await;
    let own = root_id(&w, taker).await;
    dir(&w, taker, own, "docs").await;
    let tree = tree_of(&w, "leaver").await;
    let theirs = root_id(&w, tree.person).await;
    let secret = dir(&w, tree.person, theirs, "secret").await.node.id;
    file(&w, tree.person, secret, "secret note.txt", "hush").await;
    share_with(&w, tree.person, tree.docs, taker, Permissions::ALL).await;
    Given {
        w,
        taker,
        mate,
        tree,
        secret,
    }
}

type Shown = (i64, String, i64, i32, bool);

fn shown(entries: Vec<Entry>) -> BTreeSet<Shown> {
    let one = |entry: Entry| {
        let bits = entry.permissions.bits();
        (
            entry.node.id,
            entry.name,
            entry.owner.id,
            bits,
            entry.is_mount,
        )
    };
    entries.into_iter().map(one).collect()
}

fn named(shares: Vec<Share>) -> BTreeSet<(i64, String)> {
    shares
        .into_iter()
        .map(|share| (share.id, share.sharer.username))
        .collect()
}

#[derive(Debug, PartialEq)]
struct Sight {
    entries: Vec<BTreeSet<Shown>>,
    shares: Vec<BTreeSet<(i64, String)>>,
    trail: Vec<String>,
    news: Vec<(String, String)>,
}

async fn news(w: &World, person: i64) -> Vec<(String, String)> {
    let reader = Reader {
        id: person,
        is_admin: false,
    };
    let waiting = w.cloud.home.read(reader).await.waiting.unwrap();
    let shared = waiting.into_iter().filter_map(|one| match one {
        Waiting::Shared { name, by, .. } => Some((name, by)),
        _ => None,
    });
    shared.collect()
}

async fn sight(given: &Given) -> Sight {
    let Given { w, taker, tree, .. } = given;
    let (me, docs) = (*taker, tree.docs);
    let files = w.cloud.files();
    let shares = w.cloud.shares();
    let root = root_id(w, me).await;
    let lists = [
        files.children(me, root).await,
        files.children(me, docs).await,
        files.search(me, "note", 50).await,
        files.recent(me, 50).await,
        files.trashed(me).await,
        files.starred(me).await,
        files.shared_with(me).await,
        files.find(me, tree.note).await.map(|one| vec![one]),
    ];
    let trail = files.crumbs(me, tree.note).await.unwrap();
    Sight {
        entries: lists.into_iter().map(|one| shown(one.unwrap())).collect(),
        shares: [
            shares.given_by(me).await,
            shares.received_by(me).await,
            shares.of_node(me, docs).await,
        ]
        .into_iter()
        .map(|one| named(one.unwrap()))
        .collect(),
        trail: trail.into_iter().map(|one| one.name).collect(),
        news: news(w, me).await,
    }
}

#[sqlx::test]
async fn what_was_shared_before_looks_the_same_until_the_folder_arrives(db: PgPool) {
    let given = given(db).await;
    let Given {
        w,
        taker,
        mate,
        tree,
        secret,
    } = &given;
    let (files, shares) = (w.cloud.files(), w.cloud.shares());
    let team = groups::create(&w.cloud, "team").await.unwrap().id;
    groups::set_members(&w.cloud, team, &[*taker])
        .await
        .unwrap();
    let all = terms(Permissions::ALL);
    let to_team = shares.create(tree.person, tree.docs, Grantee::Group(team), all);
    to_team.await.unwrap();
    share_with(w, *taker, tree.docs, *mate, Permissions::READ).await;
    let read = terms(Permissions::READ);
    let link = shares.create(*taker, tree.docs, Grantee::Link, read).await;
    files.set_starred(*taker, tree.note, true).await.unwrap();
    let before = sight(&given).await;
    assert!(before.trail.contains(&"docs (leaver)".to_owned()));
    let docs = ("docs".to_owned(), "leaver".to_owned());
    assert_eq!(before.news, [docs.clone(), docs]);

    begun(w, tree.person, Fate::ToUser(*taker)).await;
    assert_eq!(sight(&given).await, before);
    small_steps(w).step(None).await.unwrap();
    assert_eq!(sight(&given).await, before);
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();
    assert_eq!(sight(&given).await, before);
    assert!(files.find(*taker, *secret).await.is_err());
    assert!(files.find(*mate, tree.note).await.is_ok());
    shares.delete(*taker, link.unwrap().id).await.unwrap();
    assert_eq!(shares.given_by(*taker).await.unwrap().len(), 1);
    small_steps(w).finish(tree.person).await.unwrap();

    let root = root_id(w, *taker).await;
    let top = files.children(*taker, root).await.unwrap();
    let names: Vec<&str> = top.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Files of leaver (leaver)", "docs"]);
    assert!(top.iter().all(|one| !one.is_mount));
    let inside = files.children(*taker, top[0].node.id).await.unwrap();
    assert_eq!(inside.len(), 2, "docs and secret");
    let left = shares.of_node(*taker, tree.docs).await.unwrap();
    assert_eq!(left.len(), 2, "the group and the mate keep theirs");
    assert!(files.find(*mate, tree.note).await.is_ok());
    all_adds_up(w).await;
}

async fn works_as_a_guest(given: &Given, turn: &str) {
    moves_and_bins_as_a_guest(given, turn).await;
    let Given {
        w,
        taker,
        mate,
        tree,
        ..
    } = given;
    history::comment(&w.cloud, *taker, tree.note, turn)
        .await
        .unwrap();
    let to_mate = share_with(w, *taker, tree.note, *mate, Permissions::READ).await;
    w.cloud.shares().delete(*taker, to_mate.id).await.unwrap();
}

async fn moves_and_bins_as_a_guest(given: &Given, turn: &str) {
    let Given { w, taker, tree, .. } = given;
    let (me, docs) = (*taker, tree.docs);
    let files = w.cloud.files();
    file(w, me, docs, "note.txt", turn).await;
    let name = format!("{turn}.txt");
    let made = file(w, me, docs, &name, turn).await.node.id;
    let folder = files.create_dir(me, docs, turn).await.unwrap().node.id;
    let deeper = Target {
        parent_id: folder,
        name: name.clone(),
        is_overwrite: false,
    };
    let moved = files.relocate(me, made, deeper).await.unwrap();
    assert_eq!(moved.entry.node.id, made, "a plain move, no copy");
    let out = Target {
        parent_id: root_id(w, me).await,
        name,
        is_overwrite: false,
    };
    let taken = files.relocate(me, made, out).await.unwrap().entry.node;
    assert_eq!(taken.owner_id, me);
    assert_ne!(taken.id, made, "what is taken out is a copy of their own");
    assert!(files.trashed(me).await.unwrap().is_empty());
    files.trash(me, folder).await.unwrap();
    assert!(files.restore(me, folder).await.is_err(), "not their bin");
}

#[sqlx::test]
async fn the_receiver_works_in_it_like_anybody_else_it_is_shared_with(db: PgPool) {
    let given = given(db).await;
    let Given { w, taker, tree, .. } = &given;
    works_as_a_guest(&given, "before").await;
    begun(w, tree.person, Fate::ToUser(*taker)).await;
    works_as_a_guest(&given, "begun").await;
    small_steps(w).step(None).await.unwrap();
    works_as_a_guest(&given, "midway").await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();
    works_as_a_guest(&given, "late").await;

    small_steps(w).finish(tree.person).await.unwrap();

    let trashed = w.cloud.files().trashed(*taker).await.unwrap();
    let in_bin = "SELECT count(*) FROM nodes WHERE owner_id = $1 AND trashed_at IS NOT NULL";
    let all = count(&w.db, in_bin, *taker).await;
    assert_eq!(i64::try_from(trashed.len()).unwrap(), all);
    all_adds_up(w).await;
}

#[sqlx::test]
async fn who_leaves_the_shared_folder_sees_it_again_only_when_it_arrives(db: PgPool) {
    let given = given(db).await;
    let Given {
        w,
        taker,
        mate,
        tree,
        ..
    } = &given;
    let files = w.cloud.files();
    share_with(w, *taker, tree.docs, *mate, Permissions::READ).await;
    begun(w, tree.person, Fate::ToUser(*taker)).await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();

    files.trash(*taker, tree.docs).await.unwrap();

    assert!(files.find(*taker, tree.note).await.is_err());
    assert!(files.find(*mate, tree.note).await.is_err());
    small_steps(w).finish(tree.person).await.unwrap();
    assert!(files.find(*taker, tree.note).await.is_ok());
    all_adds_up(w).await;
}

#[sqlx::test]
async fn news_of_a_share_name_only_what_the_receiver_may_see(db: PgPool) {
    let given = given(db).await;
    let Given {
        w,
        taker,
        mate,
        tree,
        secret,
    } = &given;
    share_with(w, tree.person, *secret, *mate, Permissions::ALL).await;
    let inner = dir(w, tree.person, tree.docs, "inner").await.node.id;
    let gone = file(w, tree.person, inner, "gone.txt", "x").await.node.id;
    share_with(w, tree.person, gone, *taker, Permissions::READ).await;
    w.cloud.files().trash(tree.person, inner).await.unwrap();
    begun(w, tree.person, Fate::ToUser(*taker)).await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();

    let docs = ("docs".to_owned(), "leaver".to_owned());
    assert_eq!(news(w, *taker).await, std::slice::from_ref(&docs));

    share_with(w, *mate, *secret, *taker, Permissions::READ).await;
    assert!(w.cloud.files().find(*taker, *secret).await.is_ok());
    let secret = ("secret".to_owned(), "mate".to_owned());
    assert_eq!(news(w, *taker).await.len(), 2);
    assert!(news(w, *taker).await.contains(&secret));
}

#[sqlx::test]
async fn what_is_hidden_takes_no_place_in_a_search(db: PgPool) {
    let given = given(db).await;
    let Given {
        w,
        taker,
        tree,
        secret,
        ..
    } = &given;
    let own = root_id(w, *taker).await;
    let mine = file(w, *taker, own, "my note.txt", "mine").await.node.id;
    begun(w, tree.person, Fate::ToUser(*taker)).await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();
    sqlx::query(SECRET_NOTES)
        .bind(secret)
        .bind(MORE_THAN_A_SEARCH_LOOKS_AT)
        .execute(&w.db)
        .await
        .unwrap();

    let files = w.cloud.files();
    let found = files.search(*taker, "note", 50).await.unwrap();
    let found: BTreeSet<i64> = found.iter().map(|one| one.node.id).collect();
    assert_eq!(found, BTreeSet::from([mine, tree.note]));
    let recent = files.recent(*taker, 50).await.unwrap();
    assert_eq!(recent.len(), 1, "{recent:?}");
}
