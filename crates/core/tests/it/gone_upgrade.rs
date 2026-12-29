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
