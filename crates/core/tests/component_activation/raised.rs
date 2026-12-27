use std::collections::BTreeSet;

use acloud_rights::SNAPSHOT_READS;
use sqlx::{Connection, PgConnection, PgPool};

use crate::platform_rights;
use crate::rights;
use crate::support::TestResult;

const HOW_EACH_CHANGE_RAISES: &str = include_str!("raised.sql");
const REVISION: &str = "SELECT revision FROM plugin_rights_revision";

const READ_TABLES: [&str; 12] = [
    "exposure_policies",
    "network_zones",
    "plugin_component_approvals",
    "plugin_component_artifacts",
    "plugin_component_authorities",
    "plugin_component_edges",
    "plugin_component_generations",
    "plugin_component_grants",
    "plugin_component_members",
    "plugin_component_revoked_edges",
    "plugins",
    "users",
];

const NOT_ALWAYS: [(&str, &str, &str); 5] = [
    ("plugins", "insert", "never"),
    ("plugins", "update of id", "never"),
    ("users", "insert", "never"),
    ("users", "update of id", "never"),
    ("users", "update of is_disabled", "on a condition"),
];

const CHANGES_OF_AN_APP: [(&str, &str); 18] = [
    ("app off", "UPDATE plugins SET enabled = FALSE"),
    ("app broken", "UPDATE plugins SET status = 'error'"),
    (
        "app installed anew",
        "UPDATE plugins SET component_generation = component_generation + 1",
    ),
    (
        "everything of a scope",
        "DELETE FROM plugin_component_scopes",
    ),
    ("member", "DELETE FROM plugin_component_members"),
    ("generation", "DELETE FROM plugin_component_generations"),
    ("grant", "DELETE FROM plugin_component_grants"),
    (
        "grant for something else",
        "UPDATE plugin_component_grants SET resource = resource || 'x'",
    ),
    (
        "manifest",
        "UPDATE plugin_component_artifacts SET manifest_json = '{}'",
    ),
    (
        "trust",
        "UPDATE plugin_component_authorities SET trusted = FALSE",
    ),
    (
        "trust given anew",
        "UPDATE plugin_component_authorities SET generation = generation + 1",
    ),
    ("zone", "UPDATE network_zones SET rank = rank + 100"),
    (
        "new zone",
        "INSERT INTO network_zones VALUES ('new', 'New', 7, '{}', '', 0)",
    ),
    (
        "exposure",
        "INSERT INTO exposure_policies SELECT 'plugin', 'app', id FROM network_zones LIMIT 1",
    ),
    ("account blocked", "UPDATE users SET is_disabled = TRUE"),
    (
        "account removed",
        "DELETE FROM users WHERE username = 'ada'",
    ),
    ("every zone", "TRUNCATE network_zones CASCADE"),
    ("every grant", "TRUNCATE plugin_component_grants"),
];

const CHANGES_OF_A_CONNECTION: [(&str, &str); 4] = [
    ("connection", "DELETE FROM plugin_component_edges"),
    ("approval", "DELETE FROM plugin_component_approvals"),
    (
        "approval changed",
        "UPDATE plugin_component_approvals SET serial = serial + 1",
    ),
    (
        "connection withdrawn",
        "INSERT INTO plugin_component_revoked_edges
         SELECT scope, generation, consumer, interface_id FROM plugin_component_edges",
    ),
];

async fn everything_read(c: &mut PgConnection) -> TestResult<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    for (number, read) in SNAPSHOT_READS.iter().enumerate() {
        let shown = format!("SELECT '{number} ' || to_jsonb(one)::text FROM ({read}) one");
        let rows: Vec<String> = sqlx::query_scalar(&shown).fetch_all(&mut *c).await?;
        found.extend(rows);
    }
    Ok(found)
}

async fn each_raises(db: &PgPool, changes: &[(&str, &'static str)]) -> TestResult {
    let mut c = db.acquire().await?;
    for (what, change) in changes {
        let mut tx = c.begin().await?;
        let before: i64 = sqlx::query_scalar(REVISION).fetch_one(&mut *tx).await?;
        let known = everything_read(&mut tx).await?;

        let changed = sqlx::query(change).execute(&mut *tx).await;
        changed.map_err(|error| format!("{what}: {error}"))?;
        sqlx::query("SET CONSTRAINTS ALL IMMEDIATE")
            .execute(&mut *tx)
            .await?;

        let after: i64 = sqlx::query_scalar(REVISION).fetch_one(&mut *tx).await?;
        assert_ne!(
            everything_read(&mut tx).await?,
            known,
            "{what}: nothing changed"
        );
        assert_eq!(after, before + 1, "{what}");
        tx.rollback().await?;
    }
    Ok(())
}

#[sqlx::test]
async fn every_table_and_column_the_snapshot_reads_raises_the_revision(db: PgPool) -> TestResult {
    let _world = crate::support::world(db.clone())?;
    let mut c = db.acquire().await?;
    for (number, read) in SNAPSHOT_READS.iter().enumerate() {
        let view = format!("CREATE TEMP VIEW snapshot_read_{number} AS {read}");
        sqlx::query(&view).execute(&mut *c).await?;
    }

    let found: Vec<(String, String, String)> = sqlx::query_as(HOW_EACH_CHANGE_RAISES)
        .fetch_all(&mut *c)
        .await?;

    let tables: BTreeSet<&str> = found.iter().map(|(table, ..)| table.as_str()).collect();
    assert_eq!(tables, BTreeSet::from(READ_TABLES));
    let not_always: Vec<(&str, &str, &str)> = found
        .iter()
        .filter(|(.., how)| how != "always")
        .map(|(table, change, how)| (table.as_str(), change.as_str(), how.as_str()))
        .collect();
    assert_eq!(not_always, NOT_ALWAYS);
    Ok(())
}

#[sqlx::test]
async fn whatever_an_app_or_a_person_loses_raises_the_revision(db: PgPool) -> TestResult {
    let _stage = platform_rights::staged(db.clone()).await?;
    each_raises(&db, &CHANGES_OF_AN_APP).await
}

#[sqlx::test]
async fn whatever_a_connection_loses_raises_the_revision(db: PgPool) -> TestResult {
    let _stage = rights::staged(db.clone()).await?;
    each_raises(&db, &CHANGES_OF_A_CONNECTION).await
}
