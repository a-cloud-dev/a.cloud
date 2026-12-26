use std::time::Instant;

use sqlx::PgPool;

use crate::kit::*;

const DOCS: i64 = 20_000;
const TARGET_MEDIAN_MS: u128 = 40;
const FILES: &str = "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
    SELECT CASE WHEN n % 2 = 0 THEN $1 ELSE $2 END, ($3::bigint[])[n % 2 + 1],
           (ARRAY['Bericht','Protokoll','Rechnung','Angebot','Vertrag','Notiz','Plan','Analyse'])[n % 8 + 1]
               || ' ' || md5(n::text) || ' Quartal ' || (n % 97),
           FALSE, 1, 'text/plain', repeat('a', 64), fresh_etag(), n, n
    FROM generate_series(1, $4) n";
const ENTRIES: &str = "INSERT INTO search_doc (kind, ref_id, title, path, author_id, modified_at, locators, lang, title_tsv, indexed_at)
    SELECT 1, id, name, '/gen', owner_id, mtime,
           ARRAY[(1::bigint << 56) | owner_id, (2::bigint << 56) | id],
           'simple', to_tsvector('search_simple', name), 0
    FROM nodes WHERE parent_id IS NOT NULL";

#[sqlx::test]
async fn instant_title_search_meets_the_latency_target(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let bob = user(&w, "bob").await;
    let roots = [root_id(&w, alice).await, root_id(&w, bob).await];
    for statement in [
        "ALTER TABLE nodes DISABLE TRIGGER USER",
        FILES,
        "ALTER TABLE nodes ENABLE TRIGGER USER",
    ] {
        let mut asked = sqlx::query(statement);
        if statement == FILES {
            asked = asked.bind(alice).bind(bob).bind(roots.to_vec()).bind(DOCS);
        }
        asked.execute(&w.db).await.unwrap();
    }
    sqlx::query(ENTRIES).execute(&w.db).await.unwrap();
    sqlx::query("VACUUM ANALYZE search_doc")
        .execute(&w.db)
        .await
        .unwrap();
    let queries = [
        "bericht",
        "quartal 42",
        "rech",
        "5f4d",
        "quartl",
        "rechnung quartal",
    ];
    for query in queries {
        assert!(
            !hits(&instant(&w, alice, query).await).is_empty(),
            "{query}"
        );
    }
    let mut samples: Vec<u128> = Vec::new();
    for round in 0..40 {
        let query = queries[round % queries.len()];
        let started = Instant::now();
        instant(&w, alice, query).await;
        samples.push(started.elapsed().as_millis());
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    assert!(
        median <= TARGET_MEDIAN_MS,
        "median {median} ms over {samples:?}"
    );
}
