use std::collections::BTreeSet;

use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::filing::Target;
use acloud_core::testing::groups;
use acloud_core::testing::leaving::hand_all_but_arrive;
use acloud_core::testing::{history, locks};
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_files::locks::NewLock;
use acloud_files::shares::{Grantee, SharedWith};
use acloud_people::leaving::Step;
use sqlx::PgPool;

use crate::common::*;
use crate::leaving::{FILES, GONE, Tree, administrator, count, small_steps, tree_of};

const TEST: By<'static> = By::System("test");

pub const BROKEN_COUNTS: &str = "SELECT count(*) FROM file_counts f
    WHERE f.nodes <> (SELECT count(*) FROM nodes n WHERE n.owner_id = f.owner_id)
       OR f.version_bytes <> (SELECT coalesce(sum(v.size), 0) FROM versions v
           WHERE v.owner_id = f.owner_id)";
const STRAY: &str = "SELECT count(*) FROM nodes c JOIN nodes p ON p.id = c.parent_id
    WHERE c.owner_id <> p.owner_id";
const BROKEN_SIZES: &str = "WITH RECURSIVE live AS (
        SELECT id, id AS top FROM nodes WHERE trashed_at IS NULL
        UNION ALL
        SELECT c.id, l.top FROM live l JOIN nodes c ON c.parent_id = l.id
        WHERE c.trashed_at IS NULL)
    SELECT count(*) FROM nodes d WHERE d.is_dir AND d.trashed_at IS NULL AND d.size <> (
        SELECT coalesce(sum(n.size) FILTER (WHERE NOT n.is_dir), 0)
        FROM live l JOIN nodes n ON n.id = l.id WHERE l.top = d.id)";

pub async fn number(db: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

pub async fn all_adds_up(w: &World) {
    assert_eq!(number(&w.db, BROKEN_COUNTS).await, 0);
    assert_eq!(number(&w.db, STRAY).await, 0);
    assert_eq!(number(&w.db, BROKEN_SIZES).await, 0);
}

pub async fn begun(w: &World, person: i64, fate: Fate) {
    w.cloud
        .users
        .begin_hand_over(&TEST, person, fate)
        .await
        .unwrap();
}

async fn trashed_in(w: &World, docs: i64) -> i64 {
    count(
        &w.db,
        "SELECT id FROM nodes WHERE parent_id = $1 AND trashed_at IS NOT NULL",
        docs,
    )
    .await
}

async fn sees_nothing(w: &World, taker: i64, tree: &Tree) {
    let files = w.cloud.files();
    let trashed = trashed_in(w, tree.docs).await;
    for node in BTreeSet::from([tree.docs, tree.note, trashed]) {
        assert!(files.find(taker, node).await.is_err());
    }
    let shown = listed(w, taker).await;
    assert!(shown.is_empty(), "{shown:?}");
    let of_node = w.cloud.shares().of_node(taker, tree.docs).await;
    let shared = of_node.map_or(0, |shares| shares.len());
    assert_eq!(shared, 0, "shares of a half-moved folder");
    assert!(history::versions(&w.cloud, taker, tree.note).await.is_err());
}

async fn listed(w: &World, taker: i64) -> Vec<i64> {
    let files = w.cloud.files();
    let root = root_id(w, taker).await;
    let lists = [
        files.recent(taker, 50).await,
        files.search(taker, "note", 50).await,
        files.search(taker, "txt", 50).await,
        files.trashed(taker).await,
        files.starred(taker).await,
        files.shared_with(taker).await,
        files.children(taker, root).await,
    ];
    let given = w.cloud.shares().given_by(taker).await.unwrap();
    lists
        .into_iter()
        .flat_map(Result::unwrap)
        .map(|one| one.node.id)
        .chain(given.iter().map(|share| share.id))
        .collect()
}

type Refusals = Vec<(&'static str, Option<Error>)>;

fn target(parent_id: i64, name: &str) -> Target {
    Target {
        parent_id,
        name: name.to_owned(),
        is_overwrite: false,
    }
}

async fn changing(w: &World, taker: i64, tree: &Tree) -> Refusals {
    let files = w.cloud.files();
    let (docs, note) = (tree.docs, tree.note);
    let root = root_id(w, taker).await;
    let out = || target(root, "mine.txt");
    let other = target(docs, "other.txt");
    vec![
        (
            "write",
            try_file(w, taker, docs, "note.txt", "x").await.err(),
        ),
        ("add", try_file(w, taker, docs, "new.txt", "x").await.err()),
        ("make", files.create_dir(taker, docs, "new").await.err()),
        ("move", files.relocate(taker, note, out()).await.err()),
        ("rename", files.relocate(taker, note, other).await.err()),
        ("copy", files.copy(taker, note, out()).await.err()),
        ("touch", files.set_mtime(taker, note, 1).await.err()),
    ]
}

async fn removing(w: &World, taker: i64, tree: &Tree) -> Refusals {
    let files = w.cloud.files();
    let trashed = trashed_in(w, tree.docs).await;
    vec![
        ("trash", files.trash(taker, tree.note).await.err()),
        ("trash all", files.trash(taker, tree.docs).await.err()),
        ("restore", files.restore(taker, trashed).await.err()),
        ("purge", files.purge(taker, trashed).await.err()),
    ]
}

async fn sharing(w: &World, taker: i64, tree: &Tree) -> Refusals {
    let (docs, note) = (tree.docs, tree.note);
    let person = Grantee::Person(user(w, "somebody").await);
    let read = || terms(Permissions::READ);
    let shares = w.cloud.shares();
    let held = NewLock {
        node_id: note,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "",
        timeout: 60,
    };
    let star = w.cloud.files().set_starred(taker, note, true).await;
    let said = history::comment(&w.cloud, taker, note, "x").await;
    let link = shares.create(taker, docs, Grantee::Link, read()).await;
    vec![
        ("star", star.err()),
        ("comment", said.err()),
        (
            "share",
            shares.create(taker, docs, person, read()).await.err(),
        ),
        ("link", link.err()),
        ("lock", locks::lock(&w.cloud, taker, &held).await.err()),
    ]
}

async fn may_do_nothing(w: &World, taker: i64, tree: &Tree) {
    let all = [
        changing(w, taker, tree).await,
        removing(w, taker, tree).await,
        sharing(w, taker, tree).await,
    ];
    for (what, refusal) in all.into_iter().flatten() {
        assert!(refusal.is_some(), "the receiver could {what}");
    }
    let trashed = trashed_in(w, tree.docs).await;
    w.cloud.files().empty_trash(taker).await.unwrap();
    assert_eq!(trashed_in(w, tree.docs).await, trashed);
}

#[sqlx::test]
async fn the_receiver_gets_the_folder_whole_and_touches_nothing_before(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let tree = tree_of(&w, "leaver").await;
    share_with(&w, tree.person, tree.docs, taker, Permissions::ALL).await;
    let team = groups::create(&w.cloud, "team").await.unwrap().id;
    groups::set_members(&w.cloud, team, &[taker]).await.unwrap();
    let all = terms(Permissions::ALL);
    let shares = w.cloud.shares();
    shares
        .create(tree.person, tree.docs, Grantee::Group(team), all)
        .await
        .unwrap();
    let before = w.cloud.files().usage(taker).await.unwrap();

    begun(&w, tree.person, Fate::ToUser(taker)).await;
    sees_nothing(&w, taker, &tree).await;
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);
    sees_nothing(&w, taker, &tree).await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();
    sees_nothing(&w, taker, &tree).await;
    may_do_nothing(&w, taker, &tree).await;
    let midway = w.cloud.files().usage(taker).await.unwrap();
    assert_eq!((midway.used, midway.trashed), (before.used, before.trashed));
    small_steps(&w).finish(tree.person).await.unwrap();

    let files = w.cloud.files();
    assert!(matches!(
        w.cloud.users.find(tree.person).await,
        Err(Error::NotFound)
    ));
    let root = root_id(&w, taker).await;
    let top = files.children(taker, root).await.unwrap();
    let names: Vec<&str> = top.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Files of leaver (leaver)"]);
    let note = files.find(taker, tree.note).await.unwrap();
    assert_eq!(note.node.owner_id, taker);
    assert_eq!(files.recent(taker, 50).await.unwrap().len(), FILES + 1);
    assert_eq!(files.trashed(taker).await.unwrap().len(), 1);
    let left = shares.of_node(taker, tree.docs).await.unwrap();
    assert_eq!(left.len(), 1, "his own share is gone, the group keeps its");
    files.trash(taker, tree.note).await.unwrap();
    assert_eq!(count(&w.db, GONE, tree.person).await, 1);
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn who_was_given_the_files_keeps_working_all_the_time(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let mate = user(&w, "mate").await;
    let tree = tree_of(&w, "leaver").await;
    share_with(&w, tree.person, tree.docs, mate, Permissions::EDITOR).await;
    let shares = w.cloud.shares();
    let read = terms(Permissions::READ);
    let link = shares
        .create(tree.person, tree.docs, Grantee::Link, read)
        .await
        .unwrap();
    let SharedWith::Link { token, .. } = &link.with else {
        panic!("a link");
    };
    let files = w.cloud.files();
    let deep = files
        .children(mate, tree.docs)
        .await
        .unwrap()
        .into_iter()
        .find(|one| one.node.is_dir)
        .unwrap()
        .node
        .id;
    begun(&w, tree.person, Fate::ToUser(taker)).await;

    for turn in 0..40 {
        let body = format!("turn {turn}");
        file(&w, mate, tree.docs, "note.txt", &body).await;
        let name = format!("{turn}.new");
        let added = file(&w, mate, tree.docs, &name, &body).await.node.id;
        let deeper = target(deep, &name);
        let moved = files.relocate(mate, added, deeper).await.unwrap();
        assert_eq!(moved.entry.node.id, added, "a plain move, no copy");
        assert!(shares.open_link(token).await.is_ok());
        assert!(shares.link_find(token, tree.note).await.is_ok());
        if small_steps(&w).step(Some(tree.person)).await.unwrap() == Step::Gone {
            break;
        }
    }

    small_steps(&w).finish(tree.person).await.unwrap();
    assert!(w.cloud.users.find(tree.person).await.is_err());
    assert!(files.find(mate, tree.note).await.is_ok());
    assert!(shares.open_link(token).await.is_ok());
    let given = shares.of_node(taker, tree.docs).await.unwrap();
    assert_eq!(given.len(), 2);
    assert!(given.iter().all(|share| share.sharer.id == taker));
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn versions_comments_and_things_of_others_stay_right(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let mate = user(&w, "mate").await;
    let tree = tree_of(&w, "leaver").await;
    share_with(&w, tree.person, tree.docs, mate, Permissions::EDITOR).await;
    w.cloud
        .files()
        .set_starred(mate, tree.note, true)
        .await
        .unwrap();
    for person in [mate, tree.person] {
        history::comment(&w.cloud, person, tree.note, "said")
            .await
            .unwrap();
    }
    let mates = root_id(&w, mate).await;
    let ours = dir(&w, mate, mates, "ours").await.node.id;
    share_with(&w, mate, ours, tree.person, Permissions::EDITOR).await;
    let helped = file(&w, tree.person, ours, "helped.txt", "by the leaver").await;
    let takers = root_id(&w, taker).await;
    let his = dir(&w, taker, takers, "his").await.node.id;
    share_with(&w, taker, his, tree.person, Permissions::ALL).await;
    share_with(&w, tree.person, his, mate, Permissions::READ).await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;

    small_steps(&w).finish(tree.person).await.unwrap();

    let files = w.cloud.files();
    let versions = history::versions(&w.cloud, taker, tree.note).await.unwrap();
    assert_eq!(versions.len(), 1);
    let comments = "SELECT count(*) FROM file_comments WHERE node_id = $1";
    assert_eq!(count(&w.db, comments, tree.note).await, 2);
    assert_eq!(files.starred(mate).await.unwrap().len(), 1);
    let helped = files.find(mate, helped.node.id).await.unwrap();
    assert_eq!(helped.node.owner_id, mate);
    assert!(files.find(mate, his).await.is_ok(), "his reshare stays");
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn members_of_a_team_folder_see_nothing_before_the_end(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let ann = user(&w, "ann").await;
    let staff = groups::create(&w.cloud, "staff").await.unwrap().id;
    groups::set_members(&w.cloud, staff, &[ann]).await.unwrap();
    let team = w.cloud.teams.create("Archive", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::ALL)
        .await
        .unwrap();
    let tree = tree_of(&w, "leaver").await;
    begun(&w, tree.person, Fate::ToTeamFolder(team.id)).await;

    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();
    let files = w.cloud.files();
    let trashed = trashed_in(&w, tree.docs).await;
    assert!(files.find(ann, tree.note).await.is_err());
    assert!(files.trashed(ann).await.unwrap().is_empty());
    assert!(files.restore(ann, trashed).await.is_err());
    assert!(files.purge(ann, trashed).await.is_err());
    assert_eq!(w.cloud.teams.find(team.id).await.unwrap().usage.trashed, 0);
    small_steps(&w).finish(tree.person).await.unwrap();

    assert!(files.find(ann, tree.note).await.is_ok());
    assert_eq!(files.trashed(ann).await.unwrap().len(), 1);
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn an_export_leaves_out_files_on_their_way(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let root = root_id(&w, taker).await;
    let own = file(&w, taker, root, "own.txt", "x").await.node.id;
    let tree = tree_of(&w, "leaver").await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();

    let profiles = &w.cloud.profiles;
    let asked = [own, tree.docs, tree.note];
    let ids = profiles.exported_ids(taker).await.unwrap();
    assert_eq!(ids, [own]);
    let files = profiles.exported_files(taker, &asked).await.unwrap();
    assert_eq!(files.len(), 1, "{files:?}");
    small_steps(&w).finish(tree.person).await.unwrap();

    let ids = profiles.exported_ids(taker).await.unwrap();
    assert!(asked.iter().all(|id| ids.contains(id)));
    let files = profiles.exported_files(taker, &asked).await.unwrap();
    assert_eq!(files.len(), 3);
}
