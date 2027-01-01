use std::time::{Duration, SystemTime};

use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::filing::Target;
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_people::leaving::{Step, Steps};
use sqlx::PgPool;

use crate::common::*;

const TEST: By<'static> = By::System("test");
pub const FILES: usize = 9;
const A_FEW: i64 = 4;

pub struct Tree {
    pub person: i64,
    pub docs: i64,
    pub note: i64,
}

pub async fn tree_of(w: &World, name: &str) -> Tree {
    let person = user(w, name).await;
    let root = root_id(w, person).await;
    let docs = dir(w, person, root, "docs").await.node.id;
    let deep = dir(w, person, docs, "deep").await.node.id;
    for number in 0..FILES {
        let body = format!("{name} wrote {number}");
        file(w, person, deep, &format!("{number}.txt"), &body).await;
    }
    let note = file(w, person, docs, "note.txt", "first").await.node.id;
    file(w, person, docs, "note.txt", "second").await;
    let gone = file(w, person, docs, "gone.txt", "bye").await.node.id;
    w.cloud.files().trash(person, gone).await.unwrap();
    Tree { person, docs, note }
}

pub async fn closed(w: &World, person: i64) {
    let users = &w.cloud.users;
    users.remove(&TEST, person, Fate::Keep, 30).await.unwrap();
    users.begin_purge(&TEST, person, None).await.unwrap();
}

pub async fn administrator(w: &World) -> i64 {
    let id = user(w, "root").await;
    w.cloud.users.set_admin(id, true).await.unwrap();
    id
}

pub fn small_steps(w: &World) -> Steps<'_> {
    Steps {
        most: A_FEW,
        ..w.cloud.users.steps()
    }
}

pub async fn count(db: &PgPool, sql: &'static str, id: i64) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}

pub const OWNED: &str = "SELECT count(*) FROM nodes WHERE owner_id = $1";
const ENDS: &str = "SELECT count(*) FROM audit_events
    WHERE action = 'admin.user.erased' AND object_id = $1::text";
pub const GONE: &str = "SELECT count(*) FROM people_gone WHERE person = $1";

const BREAKS: &str = "CREATE FUNCTION breaks() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN RAISE EXCEPTION 'broken'; END $$;
    CREATE TRIGGER breaks AFTER DELETE ON versions FOR EACH STATEMENT EXECUTE FUNCTION breaks()";

const CUTS_THE_LINE: &str = "CREATE FUNCTION cuts() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN PERFORM pg_terminate_backend(pg_backend_pid()); RETURN NULL; END $$;
    CREATE TRIGGER cuts AFTER DELETE ON nodes FOR EACH STATEMENT EXECUTE FUNCTION cuts()";

#[sqlx::test]
async fn a_server_that_dies_in_a_step_loses_only_that_step(db: PgPool) {
    let w = world(db.clone());
    administrator(&w).await;
    let leaver = tree_of(&w, "leaver").await.person;
    closed(&w, leaver).await;
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);
    let left = count(&db, OWNED, leaver).await;
    sqlx::raw_sql(CUTS_THE_LINE).execute(&db).await.unwrap();

    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Failed);

    assert_eq!(count(&db, OWNED, leaver).await, left);
    sqlx::raw_sql("DROP TRIGGER cuts ON nodes")
        .execute(&db)
        .await
        .unwrap();
    w.cloud
        .users
        .begin_purge(&TEST, leaver, None)
        .await
        .unwrap();
    small_steps(&w).finish(leaver).await.unwrap();
    assert_eq!(count(&db, ENDS, leaver).await, 1);
}

#[sqlx::test]
async fn another_server_goes_on_where_the_first_one_stopped(db: PgPool) {
    let first = world(db.clone());
    administrator(&first).await;
    let leaver = tree_of(&first, "leaver").await.person;
    let all = count(&db, OWNED, leaver).await;
    closed(&first, leaver).await;

    assert_eq!(small_steps(&first).step(None).await.unwrap(), Step::Went);
    assert_eq!(small_steps(&first).step(None).await.unwrap(), Step::Went);

    let left = count(&db, OWNED, leaver).await;
    assert!(0 < left && left < all, "{left} of {all}");
    let shown = first.cloud.users.deleted().await.unwrap()[0]
        .leaving
        .clone()
        .unwrap();
    assert_eq!((shown.all, shown.done), (all - 1, all - left));
    let bystander = user(&first, "bystander").await;
    let users = &first.cloud.users;
    users.set_disabled(&TEST, bystander, true).await.unwrap();

    let second = world(db.clone());
    assert_eq!(
        small_steps(&second)
            .work(Duration::from_secs(60))
            .await
            .unwrap(),
        1
    );
    assert!(matches!(users.find(leaver).await, Err(Error::NotFound)));
    assert_eq!(count(&db, ENDS, leaver).await, 1);
    assert_eq!(count(&db, GONE, leaver).await, 1);
}

#[sqlx::test]
async fn two_servers_step_at_the_same_time_and_it_ends_once(db: PgPool) {
    let (first, second) = (world(db.clone()), world(db.clone()));
    administrator(&first).await;
    let one = tree_of(&first, "one").await.person;
    let other = tree_of(&first, "other").await.person;
    closed(&first, one).await;
    closed(&first, other).await;

    let (here, there) = (small_steps(&first), small_steps(&second));
    let (a, b, c, d) = tokio::join!(
        here.finish(one),
        there.finish(one),
        here.finish(other),
        there.finish(other)
    );

    for finished in [a, b, c, d] {
        finished.unwrap();
    }
    for person in [one, other] {
        assert_eq!(count(&db, ENDS, person).await, 1);
        assert_eq!(count(&db, GONE, person).await, 1);
        assert_eq!(count(&db, OWNED, person).await, 0);
    }
}

#[sqlx::test]
async fn who_still_writes_into_the_tree_neither_saves_it_nor_stops_it(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let mate = user(&w, "mate").await;
    let tree = tree_of(&w, "leaver").await;
    share_with(&w, tree.person, tree.docs, mate, Permissions::EDITOR).await;
    let own = root_id(&w, mate).await;
    let mine = file(&w, mate, own, "mine.txt", "mine").await.node.id;

    let writing = async {
        let (mut written, mut refused) = (0, Vec::new());
        for number in 0..40 {
            let body = format!("version {number}");
            let saved = try_file(&w, mate, tree.docs, "note.txt", &body).await;
            let added = try_file(&w, mate, tree.docs, &format!("{number}"), &body).await;
            let name = format!("moved-{number}");
            let moving = file(&w, mate, own, &name, &body).await.node.id;
            let into = Target {
                parent_id: tree.docs,
                name,
                is_overwrite: false,
            };
            let moved = w.cloud.files().relocate(mate, moving, into).await;
            if moved.is_err() {
                refused.push(moving);
            }
            written += usize::from(saved.is_ok()) + usize::from(added.is_ok());
        }
        (written, refused)
    };
    let leaving = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        closed(&w, tree.person).await;
        small_steps(&w).finish(tree.person).await
    };
    let ((written, refused), left) = tokio::join!(writing, leaving);

    left.unwrap();
    assert!(written < 80, "nothing arrives after the beginning");
    assert_eq!(count(&w.db, OWNED, tree.person).await, 0);
    assert_eq!(count(&w.db, GONE, tree.person).await, 1);
    assert!(!refused.is_empty());
    for kept in refused.into_iter().chain([mine]) {
        assert!(w.cloud.files().find(mate, kept).await.is_ok());
    }
}

#[sqlx::test]
async fn a_step_that_keeps_failing_is_shown_and_goes_on_when_it_can(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let tree = tree_of(&w, "leaver").await;
    let other = tree_of(&w, "other").await.person;
    let users = &w.cloud.users;
    closed(&w, tree.person).await;
    sqlx::raw_sql(BREAKS).execute(&w.db).await.unwrap();

    for expected in [false, false, true] {
        users.begin_purge(&TEST, tree.person, None).await.unwrap();
        let step = small_steps(&w).step(Some(tree.person)).await.unwrap();
        assert_eq!(step, Step::Failed);
        let shown = users.deleted().await.unwrap()[0].leaving.clone().unwrap();
        assert_eq!(shown.is_stuck(), expected);
        assert!(shown.due_at > acloud_base::secret::unix_now());
    }
    assert_eq!(
        small_steps(&w).step(None).await.unwrap(),
        Step::Waits,
        "it waits before the next try"
    );
    sqlx::raw_sql("DROP TRIGGER breaks ON versions")
        .execute(&w.db)
        .await
        .unwrap();
    closed(&w, other).await;
    assert_eq!(
        small_steps(&w).work(Duration::from_secs(60)).await.unwrap(),
        1,
        "others do not wait for it"
    );

    users.begin_purge(&TEST, tree.person, None).await.unwrap();
    small_steps(&w).finish(tree.person).await.unwrap();
    assert!(users.find(tree.person).await.is_err());
}

#[sqlx::test]
async fn files_of_others_stay_and_only_forget_who_changed_them(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let mate = user(&w, "mate").await;
    let root = root_id(&w, mate).await;
    let docs = dir(&w, mate, root, "ours").await.node.id;
    let leaver = tree_of(&w, "leaver").await.person;
    share_with(&w, mate, docs, leaver, Permissions::EDITOR).await;
    for number in 0..FILES {
        file(&w, leaver, docs, &format!("{number}.txt"), "leaver wrote 1").await;
    }
    let etag_before = etag(&w, mate, docs).await;
    closed(&w, leaver).await;

    small_steps(&w).finish(leaver).await.unwrap();

    let modified = "SELECT count(*) FROM nodes WHERE owner_id = $1 AND modified_by IS NULL
        AND NOT is_dir";
    assert_eq!(count(&w.db, modified, mate).await, FILES as i64);
    assert_eq!(etag(&w, mate, docs).await, etag_before);
}

async fn old_contents(w: &World) {
    let stored: Vec<String> = sqlx::query_scalar(
        "SELECT blob FROM nodes WHERE blob IS NOT NULL UNION SELECT blob FROM versions",
    )
    .fetch_all(&w.db)
    .await
    .unwrap();
    for hash in stored {
        let path = w.cloud.blobs.local(&hash).await.unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(7200))
            .unwrap();
    }
}

#[sqlx::test]
async fn contents_are_released_once_and_never_while_somebody_uses_them(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let mate = user(&w, "mate").await;
    let root = root_id(&w, mate).await;
    file(&w, mate, root, "copy.txt", "leaver wrote 3").await;
    let kept = blake3::hash(b"leaver wrote 3").to_hex();
    let tree = tree_of(&w, "leaver").await;
    old_contents(&w).await;
    closed(&w, tree.person).await;
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);
    let sweep_later = async || {
        sqlx::query("UPDATE dead_blobs SET dead_since = 0")
            .execute(&w.db)
            .await
            .unwrap();
        w.cloud.blobs.sweep().await.unwrap()
    };

    let midway = sweep_later().await;
    small_steps(&w).finish(tree.person).await.unwrap();
    let rest = sweep_later().await;

    let alone = FILES - 1;
    let note_twice_and_gone = 3;
    assert_eq!(midway + rest, (alone + note_twice_and_gone) as u64);
    assert_eq!(sweep_later().await, 0);
    assert!(w.cloud.blobs.local(&kept).await.is_ok());
}
