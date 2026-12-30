use std::borrow::Cow;

use acloud_core::testing::create_database;
use acloud_people::gone::{Standing, standing_of};
use sqlx::migrate::Migrator;
use sqlx::{Connection, PgConnection};

const NEWEST_OF_0_8_1: i64 = 1430;
const EARLIER: &str = "
INSERT INTO users (id, username, display_name, password, is_admin, created_at)
    OVERRIDING SYSTEM VALUE
    VALUES (1, 'ada', 'Ada', '', TRUE, 0), (2, 'bob', 'Bob', '', FALSE, 0),
           (3, 'ann', 'Ann', '', FALSE, 0);
INSERT INTO groups (id, name) OVERRIDING SYSTEM VALUE VALUES (1, 'Pilots');
INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
    VALUES ('notes', '1.0.0', 'component', '{}', 0, 0);
INSERT INTO plugin_resources (tenant, plugin_id, kind, resource_id, owner_id, shared, created_at)
    VALUES ('main', 'notes', 'page', 'owned', 2, FALSE, 0),
           ('main', 'notes', 'page', 'co-managed', 2, FALSE, 0),
           ('main', 'notes', 'page', 'orphan', NULL, FALSE, 0),
           ('main', 'notes', 'page', 'orphan-lent', NULL, FALSE, 0),
           ('main', 'notes', 'page', 'of-ann', 3, FALSE, 0),
           ('main', 'notes', 'page', 'team', NULL, TRUE, 0),
           ('main', 'notes', 'page', 'team-of-group', NULL, TRUE, 0),
           ('main', 'notes', 'page', 'team-of-nobody', NULL, TRUE, 0);
INSERT INTO plugin_resource_shares
    (tenant, plugin_id, kind, resource_id, user_id, group_id, actions, created_at)
    VALUES ('main', 'notes', 'page', 'co-managed', 3, NULL, '{share,read}', 0),
           ('main', 'notes', 'page', 'orphan-lent', 3, NULL, '{share,read}', 0),
           ('main', 'notes', 'page', 'team', 3, NULL, '{share,read}', 0),
           ('main', 'notes', 'page', 'team-of-group', NULL, 1, '{share,read}', 0);
INSERT INTO audit_events
    (at, action, outcome, object_type, object_id, actor_name, object_label, ip, user_agent)
    SELECT *, '', '', '', '' FROM (VALUES (5, 'admin.user.purge', 'ok', 'user', '77'),
           (6, 'admin.user.delete', 'ok', 'user', '77'),
           (6, 'admin.user.delete', 'ok', 'user', '2'),
           (7, 'admin.user.purge', 'fail', 'user', '78'),
           (7, 'admin.user.purge', 'ok', 'user', ''),
           (7, 'admin.user.purge', 'ok', 'user', '99999999999999999999')) AS known";
const RESOURCES: &str =
    "SELECT string_agg(r::text, E'\\n' ORDER BY number) FROM plugin_resources r";
const LEFT: &str = "SELECT resource_id FROM plugin_resources_left
    JOIN plugin_resources USING (number) ORDER BY number";

async fn text(database: &mut PgConnection, sql: &'static str) -> String {
    sqlx::query_scalar(sql).fetch_one(database).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_of_0_8_1_keeps_its_things_and_learns_who_is_gone() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let all = sqlx::migrate!();
    let earlier = all.iter().filter(|one| one.version <= NEWEST_OF_0_8_1);
    Migrator {
        migrations: Cow::Owned(earlier.cloned().collect()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::raw_sql(EARLIER).execute(&mut database).await.unwrap();
    let before = text(&mut database, RESOURCES).await;

    all.run(&mut database).await.unwrap();

    assert_eq!(text(&mut database, RESOURCES).await, before);
    let left: Vec<String> = sqlx::query_scalar(LEFT)
        .fetch_all(&mut database)
        .await
        .unwrap();
    assert_eq!(left, [""; 0]);
    let asked = [77, 78, 2].map(Some);
    let known = standing_of(&mut database, &asked).await.unwrap();
    let expected = [Standing::Gone, Standing::Unknown, Standing::Active];
    assert_eq!(known, expected);

    sqlx::query("DELETE FROM users WHERE id = 3")
        .execute(&mut database)
        .await
        .unwrap();
    let left: Vec<String> = sqlx::query_scalar(LEFT)
        .fetch_all(&mut database)
        .await
        .unwrap();
    assert_eq!(left, ["of-ann", "team"]);
}

const NEWEST_BEFORE_APPS_KNEW_PEOPLE: i64 = 1485;
const APPS_AT_WORK: &str = "
INSERT INTO users (id, username, display_name, password, is_admin, created_at)
    OVERRIDING SYSTEM VALUE
    VALUES (1, 'ada', 'Ada', '', TRUE, 0), (2, 'bob', 'Bob', '', FALSE, 0),
           (3, 'ann', 'Ann', '', FALSE, 0), (4, 'cid', 'Cid', '', FALSE, 0),
           (5, 'dot', 'Dot', '', FALSE, 0);
INSERT INTO groups (id, name) OVERRIDING SYSTEM VALUE VALUES (1, 'Pilots');
INSERT INTO group_members (group_id, user_id) VALUES (1, 4);
INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
    VALUES ('notes', '1.0.0', 'component', '{}', 0, 0),
           ('removed-long-ago', '1.0.0', 'component', '{}', 0, 0);
INSERT INTO plugin_resources (tenant, plugin_id, kind, resource_id, owner_id, shared, created_at)
    VALUES ('main', 'notes', 'page', 'owned', 2, FALSE, 0),
           ('main', 'notes', 'page', 'team', NULL, TRUE, 0);
INSERT INTO plugin_resource_shares
    (tenant, plugin_id, kind, resource_id, user_id, group_id, actions, created_at)
    VALUES ('main', 'notes', 'page', 'team', 3, NULL, '{share,read}', 0),
           ('main', 'notes', 'page', 'team', NULL, 1, '{read}', 0);
INSERT INTO nodes (id, owner_id, name, is_dir, mime, etag, mtime, created_at)
    OVERRIDING SYSTEM VALUE VALUES (900, 1, 'kept', TRUE, 'httpd/unix-directory', 'a', 0, 0);
INSERT INTO plugin_file_grants
    (tenant, plugin_id, node_id, person_id, can_write, given_at, by_opening)
    VALUES ('main', 'notes', 900, 1, TRUE, 0, FALSE),
           ('main', 'removed-long-ago', 900, 1, TRUE, 0, FALSE);
DELETE FROM plugins WHERE id = 'removed-long-ago'";

#[tokio::test(flavor = "multi_thread")]
async fn apps_keep_the_people_of_their_things_and_removed_apps_no_files() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let all = sqlx::migrate!();
    let earlier = all
        .iter()
        .filter(|one| one.version <= NEWEST_BEFORE_APPS_KNEW_PEOPLE);
    Migrator {
        migrations: Cow::Owned(earlier.cloned().collect()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::raw_sql(APPS_AT_WORK)
        .execute(&mut database)
        .await
        .unwrap();

    all.run(&mut database).await.unwrap();

    let met: Vec<i64> = sqlx::query_scalar(
        "SELECT person_id FROM plugin_people WHERE plugin_id = 'notes' ORDER BY 1",
    )
    .fetch_all(&mut database)
    .await
    .unwrap();
    assert_eq!(met, [2, 3, 4]);
    let given: Vec<String> = sqlx::query_scalar("SELECT plugin_id FROM plugin_file_grants")
        .fetch_all(&mut database)
        .await
        .unwrap();
    assert_eq!(given, ["notes"]);
}
