use sqlx::PgPool;

use crate::kit::*;

const MIGRATION: &str = include_str!("../../migrations/1050_built_in_apps_are_gone.sql");

const LEFTOVERS: &str = "
INSERT INTO iam_rules (name, effect, actions, scope_kind, scope_id, created_at, updated_at) VALUES
    ('space', 'deny', ARRAY['files.node.delete'], 'space', 1, 0, 0),
    ('call', 'deny', ARRAY['files.node.delete'], 'call', 1, 0, 0),
    ('wiki', 'deny', ARRAY['wiki.page.edit'], NULL, NULL, 0, 0),
    ('projects', 'deny', ARRAY['files.node.delete', 'projects.project.view'], NULL, NULL, 0, 0),
    ('calls', 'deny', ARRAY['calls.room.start'], NULL, NULL, 0, 0),
    ('files', 'deny', ARRAY['files.node.delete'], NULL, NULL, 0, 0),
    ('calendar', 'deny', ARRAY['collections.items.write'], 'collection', 1, 0, 0);
INSERT INTO search_doc (kind, ref_id, title, modified_at, locators, title_tsv, indexed_at)
    SELECT kind, 1, 'kind ' || kind, 0, '{}', ''::tsvector, 0 FROM unnest(ARRAY[1, 2, 3, 6]) AS kind;
INSERT INTO search_outbox (kind, ref_id, op, lane, run_after, created_at)
    SELECT kind, 1, 1, 1, 0, 0 FROM unnest(ARRAY[1, 2, 3, 6, 20, 21]) AS kind;
INSERT INTO settings (key, value) VALUES ('instance.apps_off', 'wiki'), ('instance.name', 'kept');
INSERT INTO notification_preferences (user_id, app, enabled)
    SELECT id, app, FALSE FROM users CROSS JOIN unnest(ARRAY['wiki', 'projects', 'files']) AS app;
";

async fn left(w: &World, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql)
        .fetch_all(&w.db)
        .await
        .expect("left")
}

#[sqlx::test]
async fn the_rules_search_rows_and_settings_of_deleted_apps_are_removed_and_the_rest_stays(
    db: PgPool,
) {
    let w = world(db);
    user(&w, "ann").await;
    let rules = "SELECT name FROM iam_rules ORDER BY name";
    assert!(left(&w, rules).await.is_empty(), "no built-in rule is left");
    for script in [LEFTOVERS, MIGRATION] {
        sqlx::raw_sql(script).execute(&w.db).await.expect("script");
    }
    assert_eq!(left(&w, rules).await, ["calendar", "files"]);
    let docs = "SELECT kind::text FROM search_doc ORDER BY kind";
    assert_eq!(left(&w, docs).await, ["1", "6"]);
    let queued = "SELECT kind::text FROM search_outbox ORDER BY kind";
    assert_eq!(left(&w, queued).await, ["1", "6"]);
    let settings = "SELECT key FROM settings WHERE key LIKE 'instance.%' ORDER BY key";
    assert_eq!(left(&w, settings).await, ["instance.name"]);
    let preferences = "SELECT app FROM notification_preferences";
    assert_eq!(left(&w, preferences).await, ["files"]);
}
