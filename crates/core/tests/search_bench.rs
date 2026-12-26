#![expect(dead_code, clippy::expect_used, clippy::unwrap_used)]

#[path = "it/common.rs"]
mod common;

use std::io::Write;
use std::time::Instant;

use acloud_base::Ctx;
use acloud_base::secret::unix_now;
use acloud_search::{Among, Mode, Patience, Query};
use common::{World, world};
use sqlx::PgPool;

const USERS: i64 = 200;
const SHARED_FOLDERS: i64 = 100;
const CHUNKS_PER_DOC: i64 = 10;
const DEFAULT_CHUNKS: i64 = 100_000;
const VOCABULARY: i64 = 3000;
const RUNS: usize = 200;
const TARGETS: &str = include_str!("../../../docs/quality-targets.toml");

fn chunks() -> i64 {
    std::env::var("SEARCH_BENCH_CHUNKS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_CHUNKS)
}

fn target(key: &str) -> i64 {
    let search = TARGETS.split("[search]").nth(1).unwrap_or_default();
    search
        .lines()
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim().parse().ok())?
        })
        .unwrap_or(i64::MAX)
}

async fn run(world: &World, sql: &str) {
    sqlx::query(sql).execute(&world.db).await.expect(sql);
}

async fn people_and_folders(w: &World) {
    run(w, "ALTER TABLE nodes DISABLE TRIGGER USER").await;
    run(w, &format!("INSERT INTO users (username, display_name, password, created_at) SELECT 'u' || g, 'User ' || g, 'x', 0 FROM generate_series(1, {USERS}) g")).await;
    run(w, "INSERT INTO nodes (owner_id, name, is_dir, mime, etag, mtime, created_at) SELECT id, '', TRUE, 'httpd/unix-directory', fresh_etag(), 0, 0 FROM users").await;
    run(
        w,
        &format!(
            "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at)
        SELECT o.id, r.id, 'shared-' || g, TRUE, 'httpd/unix-directory', fresh_etag(), 0, 0
        FROM generate_series(1, {SHARED_FOLDERS}) g
        JOIN users o ON o.username = 'u' || (2 + g % {})
        JOIN nodes r ON r.owner_id = o.id AND r.parent_id IS NULL",
            USERS - 1
        ),
    )
    .await;
    run(
        w,
        "INSERT INTO shares (node_id, sharer_id, user_id, permissions, created_at)
        SELECT n.id, n.owner_id, (SELECT id FROM users WHERE username = 'u1'), 1, 0
        FROM nodes n WHERE n.name LIKE 'shared-%'",
    )
    .await;
}

async fn documents(w: &World, docs: i64) {
    run(w, &format!("INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
        SELECT f.owner_id, f.id, 'doc-' || g, FALSE, 1, 'text/plain', repeat('a', 64), fresh_etag(), g, g
        FROM generate_series(1, {docs}) g
        JOIN nodes f ON f.name = 'shared-' || (1 + g % {SHARED_FOLDERS})
        WHERE g % 4 = 0")).await;
    run(w, &format!("INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
        SELECT u.id, r.id, 'doc-' || g, FALSE, 1, 'text/plain', repeat('a', 64), fresh_etag(), g, g
        FROM generate_series(1, {docs}) g
        JOIN users u ON u.username = 'u' || (1 + g % {USERS})
        JOIN nodes r ON r.owner_id = u.id AND r.parent_id IS NULL
        WHERE g % 4 <> 0")).await;
    run(w, "ALTER TABLE nodes ENABLE TRIGGER USER").await;
}

fn words_sql(count: i64) -> String {
    format!(
        "(SELECT string_agg(v.word, ' ') FROM (SELECT (ARRAY(SELECT 'w' || to_hex(i * 7919) FROM generate_series(1, {VOCABULARY}) i))[1 + floor(power(random(), 3) * {VOCABULARY})::int] AS word FROM generate_series(1, {count}) k WHERE k = k) v)"
    )
}

async fn index_rows(w: &World) {
    run(w, "INSERT INTO search_doc (kind, ref_id, title, path, author_id, modified_at, locators, lang, title_tsv, indexed_at)
        SELECT 1, n.id, 'Bericht ' || substr(md5(n.id::text), 1, 6) || ' ' || n.name, '/gen', n.owner_id, n.mtime,
               ARRAY[(2::bigint << 56) | n.parent_id, (2::bigint << 56) | n.id, (1::bigint << 56) | n.owner_id],
               'simple', to_tsvector('search_simple', 'Bericht ' || substr(md5(n.id::text), 1, 6) || ' ' || n.name), 0
        FROM nodes n WHERE n.name LIKE 'doc-%'").await;
    run(w, &format!("INSERT INTO search_chunk (doc_id, kind, seq, lang, body, tsv, locators, hash)
        SELECT b.doc_id, 1, b.seq, 'simple', b.body, to_tsvector('search_simple', b.body), b.locators, md5(b.body)
        FROM (SELECT d.id AS doc_id, s AS seq, d.locators, {} AS body
              FROM search_doc d CROSS JOIN generate_series(0, {} - 1) s) b", words_sql(60), CHUNKS_PER_DOC)).await;
    run(w, "VACUUM ANALYZE search_doc").await;
    run(w, "VACUUM ANALYZE search_chunk").await;
    run(w, "ANALYZE nodes").await;
}

fn asked(query: &str, mode: Mode) -> Query {
    Query {
        text: query.to_owned(),
        mode,
        patience: Patience::Usual,
        kinds: Vec::new(),
        limit: 20,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: unix_now(),
    }
}

async fn measure(w: &World, user: i64, mode: Mode, queries: &[String]) -> (u128, u128) {
    let mut samples = Vec::new();
    for round in 0..RUNS + 20 {
        let started = Instant::now();
        let query = asked(&queries[round % queries.len()], mode);
        let ctx = Ctx::person(user, &w.cloud.iam);
        let search = &w.cloud.search;
        search.find(&ctx, &Among::EVERYTHING, &query).await.unwrap();
        if round >= 20 {
            samples.push(started.elapsed().as_millis());
        }
    }
    samples.sort_unstable();
    (
        samples[samples.len() / 2],
        samples[samples.len() * 95 / 100],
    )
}

fn word_queries() -> Vec<String> {
    (1..=40i64)
        .map(|i| format!("w{:x}", (1 + (i * i) % 400) * 7919))
        .chain(
            (1..=20i64).map(|i| format!("w{:x} w{:x}", (1 + i * 13) * 7919, (1 + i * 29) * 7919)),
        )
        .collect()
}

fn title_queries() -> Vec<String> {
    [
        "berich",
        "bericht",
        "doc-1",
        "doc-4",
        "bericht doc",
        "dok",
        "bericth",
        "doc-99",
    ]
    .iter()
    .map(|q| (*q).to_owned())
    .collect()
}

#[sqlx::test]
#[ignore = "benchmark: cargo xtask search-bench"]
async fn search_latency_on_a_generated_corpus(db: PgPool) {
    let w = world(db);
    let docs = chunks() / CHUNKS_PER_DOC;
    people_and_folders(&w).await;
    documents(&w, docs).await;
    index_rows(&w).await;
    let user: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'u1'")
        .fetch_one(&w.db)
        .await
        .unwrap();
    let (titles_p50, titles_p95) = measure(&w, user, Mode::Instant, &title_queries()).await;
    let (words_p50, words_p95) = measure(&w, user, Mode::Full, &word_queries()).await;
    let corpus: i64 = sqlx::query_scalar("SELECT count(*) FROM search_chunk")
        .fetch_one(&w.db)
        .await
        .unwrap();
    let full_size = corpus >= target("chunks_in_benchmark");
    let mut out = std::io::stdout();
    writeln!(out, "search-bench chunks={corpus} instant_titles p50={titles_p50}ms p95={titles_p95}ms words p50={words_p50}ms p95={words_p95}ms targets_enforced={full_size}").unwrap();
    if full_size {
        assert!(
            titles_p95 <= target("instant_titles_p95_ms") as u128,
            "instant titles p95 {titles_p95} ms"
        );
        assert!(
            words_p95 <= target("words_p95_ms") as u128,
            "words p95 {words_p95} ms"
        );
    }
}
