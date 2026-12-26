use acloud_core::search::{Kind, Lane, Op, touch};
use sqlx::PgPool;

use crate::kit::*;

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
        w.cloud.search.claim("one", Lane::Fast, 20),
        w.cloud.search.claim("two", Lane::Fast, 20)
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
    let claimed = w.cloud.search.claim("dead", Lane::Fast, 10).await.unwrap();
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
    let mut conn = w.db.acquire().await.unwrap();
    touch(&mut conn, Kind::File, 999_999, Op::Upsert, Lane::Fast, 0)
        .await
        .unwrap();
    drop(conn);
    for _ in 0..10 {
        sqlx::query("UPDATE search_outbox SET run_after = 0")
            .execute(&w.db)
            .await
            .unwrap();
        let jobs = w.cloud.search.claim("w", Lane::Fast, 5).await.unwrap();
        for job in jobs {
            w.cloud.search.fail(&job, "boom").await.unwrap();
        }
    }
    let backlog = w.cloud.search.backlog().await.unwrap();
    assert_eq!((backlog.pending, backlog.dead), (0, 1));
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(
        w.cloud
            .search
            .claim("w", Lane::Fast, 5)
            .await
            .unwrap()
            .is_empty()
    );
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
    let mut connection = w.db.acquire().await.unwrap();
    touch(&mut connection, Kind::File, 1, Op::Delete, Lane::Fast, 0)
        .await
        .unwrap();
    sqlx::query("UPDATE search_outbox SET run_after = 0")
        .execute(&w.db)
        .await
        .unwrap();

    let step = w.cloud.search.work_if_waiting("one").await.unwrap();

    assert_eq!(step.done, 1);
}
