use acloud_core::testing::clock::an_hour_behind_this_server;
use acloud_search::testing::{claim, fail};
use acloud_search::{GivenUp, Kind, Op, Ref, backlog, given_up, touch, try_again};
use sqlx::PgPool;

use crate::kit::*;

async fn queue(w: &World, id: i64, op: Op) {
    let mut tx = w.cloud.base.begin();
    let file = Ref {
        kind: Kind::File,
        id,
    };
    touch(&mut tx, &[file], op).await.unwrap();
    tx.commit().await.unwrap();
}

async fn pending(w: &World) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM search_outbox WHERE claimed_by IS NULL")
        .fetch_one(&w.db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_domain_write_and_its_outbox_row_commit_or_roll_back_together(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    let before = pending(&w).await;
    let mut tx = w.db.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at)
         VALUES ($1, $2, 'rolled.txt', TRUE, 'httpd/unix-directory', fresh_etag(), 0, 0)",
    )
    .bind(alice)
    .bind(root)
    .execute(&mut *tx)
    .await
    .unwrap();
    assert!(pending(&w).await == before);
    tx.rollback().await.unwrap();
    assert_eq!(pending(&w).await, before);
    file(&w, alice, root, "kept.txt", "x").await;
    assert!(pending(&w).await > before);
}

#[sqlx::test]
async fn a_burst_of_edits_is_one_job(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    let entry = file(&w, alice, root, "burst.txt", "one").await;
    sqlx::query("DELETE FROM search_outbox")
        .execute(&w.db)
        .await
        .unwrap();
    for round in 0..20 {
        file(&w, alice, root, "burst.txt", &format!("round {round}")).await;
    }
    let rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM search_outbox WHERE kind = 1 AND ref_id = $1")
            .bind(entry.node.id)
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test]
async fn the_index_matches_the_domain_after_creates_renames_moves_and_deletes(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    let a = dir(&w, alice, root, "alpha").await.node.id;
    let b = dir(&w, alice, root, "beta").await.node.id;
    let inner = dir(&w, alice, a, "inner").await.node.id;
    let leaf = file(&w, alice, inner, "leaf.txt", "leaf text")
        .await
        .node
        .id;
    index(&w).await;
    let path: String =
        sqlx::query_scalar("SELECT path FROM search_doc WHERE kind = 1 AND ref_id = $1")
            .bind(leaf)
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(path, "/alpha/inner");
    w.cloud
        .files()
        .relocate(
            alice,
            inner,
            acloud_core::testing::filing::Target {
                parent_id: b,
                name: "inner".to_owned(),
                is_overwrite: false,
            },
        )
        .await
        .unwrap();
    index(&w).await;
    let path: String =
        sqlx::query_scalar("SELECT path FROM search_doc WHERE kind = 1 AND ref_id = $1")
            .bind(leaf)
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(path, "/beta/inner");
    let moved: bool = sqlx::query_scalar("SELECT locators @> ARRAY[(2::bigint << 56) | $2] FROM search_doc WHERE kind = 1 AND ref_id = $1")
        .bind(leaf)
        .bind(b)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert!(moved);
    let chunk_moved: bool = sqlx::query_scalar("SELECT bool_and(c.locators = d.locators) FROM search_chunk c JOIN search_doc d ON d.id = c.doc_id WHERE d.ref_id = $1")
        .bind(leaf)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert!(chunk_moved);
    w.cloud.files().trash(alice, b).await.unwrap();
    index(&w).await;
    let live: i64 =
        sqlx::query_scalar("SELECT count(*) FROM search_doc WHERE ref_id = $1 AND kind = 1")
            .bind(leaf)
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(live, 0);
}

#[sqlx::test]
async fn two_workers_never_claim_the_same_job(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    for n in 0..30 {
        file(&w, alice, root, &format!("f{n}.txt"), "x").await;
    }
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
    let (first, second) = tokio::join!(
        claim(&w.cloud.base, "one", 20),
        claim(&w.cloud.base, "two", 20)
    );
    let (first, second) = (first.unwrap(), second.unwrap());
    assert!(first.iter().all(|a| second.iter().all(|b| a.id != b.id)));
    assert!(first.len() + second.len() >= 30);
}

#[sqlx::test]
async fn a_killed_worker_loses_nothing(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    file(&w, alice, root, "survivor.txt", "x").await;
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
    let claimed = claim(&w.cloud.base, "dead", 10).await.unwrap();
    assert!(!claimed.is_empty());
    sqlx::query(
        "UPDATE search_outbox SET claimed_at = claimed_at - 1000 WHERE claimed_by = 'dead'",
    )
    .execute(&w.db)
    .await
    .unwrap();
    index(&w).await;
    let found: i64 =
        sqlx::query_scalar("SELECT count(*) FROM search_doc WHERE title = 'survivor.txt'")
            .fetch_one(&w.db)
            .await
            .unwrap();
    assert_eq!(found, 1);
}

#[sqlx::test]
async fn failing_jobs_back_off_and_end_up_dead_after_ten_tries(db: PgPool) {
    let w = world(db);
    queue(&w, 999_999, Op::Upsert).await;
    for _ in 0..10 {
        sqlx::query("UPDATE search_outbox SET run_after = 0")
            .execute(&w.db)
            .await
            .unwrap();
        let jobs = claim(&w.cloud.base, "w", 5).await.unwrap();
        for job in jobs {
            fail(&w.cloud.base, &job, "boom").await.unwrap();
        }
    }
    let backlog = backlog(&mut w.cloud.base.connection().await.unwrap())
        .await
        .unwrap();
    assert_eq!((backlog.pending, backlog.dead), (0, 1));
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(claim(&w.cloud.base, "w", 5).await.unwrap().is_empty());
}

#[sqlx::test]
async fn file_content_is_extracted_once_per_blob_and_replaced_on_change(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    file(&w, alice, root, "a.txt", "alpha paragraph about turnips").await;
    file(&w, alice, root, "b.txt", "alpha paragraph about turnips").await;
    index(&w).await;
    let cached: i64 = sqlx::query_scalar("SELECT count(*) FROM search_extract_cache")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(cached, 1);
    assert_eq!(hits(&find(&w, alice, "turnips").await).len(), 2);
    file(&w, alice, root, "a.txt", "beta paragraph about radishes").await;
    index(&w).await;
    assert_eq!(titles(&find(&w, alice, "turnips").await), ["b.txt"]);
    assert_eq!(titles(&find(&w, alice, "radishes").await), ["a.txt"]);
}

#[sqlx::test]
async fn a_worker_at_rest_still_takes_a_new_job_at_once(db: PgPool) {
    let w = world(db);
    w.cloud.search.index_now().await.unwrap();
    let rested = w.cloud.search.work_if_waiting("one").await.unwrap();
    assert_eq!(rested.done, 0);
    queue(&w, 1, Op::Delete).await;
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();

    let step = w.cloud.search.work_if_waiting("one").await.unwrap();

    assert_eq!(step.done, 1);
}

const GIVEN_UP: &str = "UPDATE search_outbox SET attempts = 100, last_error = 'broken'
    WHERE kind = 1 AND ref_id = $1";
const BOTH_LANES: &str = "SELECT search_touch(1::smallint, $1, 1::smallint, lane::smallint, 0)
    FROM generate_series(0, 1) AS lane";

async fn give_up_on(w: &World, id: i64) {
    for statement in [BOTH_LANES, GIVEN_UP] {
        sqlx::query(statement)
            .bind(id)
            .execute(&w.db)
            .await
            .unwrap();
    }
}

async fn indexed_parts(w: &World, id: i64) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM search_chunk c JOIN search_doc d ON d.id = c.doc_id
         WHERE d.kind = 1 AND d.ref_id = $1",
    )
    .bind(id)
    .fetch_one(&w.db)
    .await
    .unwrap()
}

async fn indexed_file(w: &World) -> (i64, i64) {
    let alice = user(w, "alice").await;
    let root = root_id(w, alice).await;
    let id = file(w, alice, root, "stuck.txt", "oldword").await.node.id;
    index(w).await;
    assert!(indexed_parts(w, id).await > 0);
    (alice, id)
}

#[sqlx::test]
async fn new_content_gets_new_tries_after_a_job_was_given_up(db: PgPool) {
    let w = world(db);
    let (alice, id) = indexed_file(&w).await;
    give_up_on(&w, id).await;

    let root = root_id(&w, alice).await;
    file(&w, alice, root, "stuck.txt", "newword").await;
    index(&w).await;

    assert_eq!(hits(&find(&w, alice, "newword").await).len(), 1);
    assert!(hits(&find(&w, alice, "oldword").await).is_empty());
}

#[sqlx::test]
async fn a_deleted_file_leaves_the_index_after_a_job_was_given_up(db: PgPool) {
    let w = world(db);
    let (alice, id) = indexed_file(&w).await;
    give_up_on(&w, id).await;

    w.cloud.files().trash(alice, id).await.unwrap();
    w.cloud.files().purge(alice, id).await.unwrap();
    index(&w).await;

    assert_eq!(indexed_parts(&w, id).await, 0);
}

#[sqlx::test]
async fn a_trashed_file_leaves_the_index_after_a_job_was_given_up(db: PgPool) {
    let w = world(db);
    let (alice, id) = indexed_file(&w).await;
    give_up_on(&w, id).await;

    w.cloud.files().trash(alice, id).await.unwrap();
    index(&w).await;

    assert_eq!(indexed_parts(&w, id).await, 0);
}

#[sqlx::test]
async fn a_change_leaves_the_claim_and_the_count_of_a_running_job(db: PgPool) {
    let w = world(db);
    let (_, id) = indexed_file(&w).await;
    queue(&w, id, Op::Upsert).await;
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
    let claimed = claim(&w.cloud.base, "busy", 10).await.unwrap();
    assert!(!claimed.is_empty());
    sqlx::query("UPDATE search_outbox SET attempts = 3 WHERE claimed_by = 'busy'")
        .execute(&w.db)
        .await
        .unwrap();

    queue(&w, id, Op::Upsert).await;

    let rows: Vec<(Option<String>, i32)> = sqlx::query_as(
        "SELECT claimed_by, attempts FROM search_outbox
         WHERE kind = 1 AND ref_id = $1 AND lane = 0 ORDER BY id",
    )
    .bind(id)
    .fetch_all(&w.db)
    .await
    .unwrap();
    assert_eq!(rows, [(Some("busy".to_owned()), 3), (None, 0)]);
}

const STUCK: &str = "UPDATE search_outbox SET attempts = $2, last_error = $3, run_after = 0
    WHERE ref_id = $1";

async fn stuck(w: &World, id: i64, attempts: i32, reason: Option<&str>) {
    queue(w, id, Op::Upsert).await;
    sqlx::query(STUCK)
        .bind(id)
        .bind(attempts)
        .bind(reason)
        .execute(&w.db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn given_up_jobs_are_counted_by_reason_and_get_their_tries_again(db: PgPool) {
    let w = world(db);
    stuck(&w, 1, 10, None).await;
    stuck(&w, 2, 10, Some("storage failure")).await;
    stuck(&w, 3, 12, Some("storage failure")).await;
    stuck(&w, 4, 3, Some("database failure")).await;
    let mut c = w.db.acquire().await.unwrap();
    let counted = |found: Vec<GivenUp>| -> Vec<(String, i64)> {
        let pairs = found.into_iter().map(|one| (one.reason, one.count));
        pairs.collect()
    };

    let found = counted(given_up(&mut c).await.unwrap());
    let again = try_again(&mut c).await.unwrap();

    assert_eq!(
        found,
        [("storage failure".to_owned(), 2), (String::new(), 1)]
    );
    assert_eq!(again, 3);
    assert_eq!(backlog(&mut c).await.unwrap().dead, 0);
    assert_eq!(claim(&w.cloud.base, "one", 10).await.unwrap().len(), 4);
}

async fn one_job(w: &World) {
    let alice = user(w, "alice").await;
    let root = root_id(w, alice).await;
    sqlx::query("DELETE FROM search_outbox")
        .execute(&w.db)
        .await
        .unwrap();
    file(w, alice, root, "one.txt", "one").await;
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
}

#[sqlx::test]
async fn a_server_with_a_fast_clock_leaves_claimed_jobs_to_their_worker(db: PgPool) {
    one_job(&world(db.clone())).await;
    let late = world(an_hour_behind_this_server(&db).await.unwrap());
    sqlx::query(
        "UPDATE search_outbox SET claimed_by = 'other', claimed_at = extract(epoch FROM now())",
    )
    .execute(&late.db)
    .await
    .unwrap();

    let taken = claim(&late.cloud.base, "fast", 10).await.unwrap();

    assert!(taken.is_empty(), "{taken:?}");
}

#[sqlx::test]
async fn who_lost_the_claim_on_a_job_settles_nothing(db: PgPool) {
    let w = world(db);
    one_job(&w).await;
    let lost = claim(&w.cloud.base, "slow", 10).await.unwrap();
    sqlx::query("UPDATE search_outbox SET claimed_by = 'other'")
        .execute(&w.db)
        .await
        .unwrap();

    fail(&w.cloud.base, &lost[0], "late").await.unwrap();

    assert_eq!(pending(&w).await, 0);
}
