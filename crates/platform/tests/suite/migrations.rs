use acloud_core::capabilities::CapabilityError;

use crate::harness::{Env, NOTES, SCHEMA, migration};

const ADD: &str = "INSERT INTO notes (title) VALUES ($1)";

#[tokio::test(flavor = "multi_thread")]
async fn a_malicious_migration_cannot_leave_its_schema() {
    let env = Env::migrated().await;
    let hostile = [
        "CREATE TABLE public.stolen (tenant text NOT NULL)",
        "INSERT INTO public.users (username) VALUES ('x')",
        "UPDATE users SET is_admin = true",
        "DROP TABLE public.users",
        "ALTER TABLE users ADD COLUMN x int",
        "CREATE TABLE copy (tenant text NOT NULL, a text DEFAULT pg_read_file('x'))",
        "CREATE TABLE open (id int)",
        "CREATE TABLE open (tenant text, id int)",
        "CREATE TABLE open (tenant text NOT NULL, id int PRIMARY KEY)",
        "CREATE TABLE open (tenant text NOT NULL, id int, UNIQUE (id) INCLUDE (tenant))",
        "CREATE TABLE open (tenant text NOT NULL, note bigint REFERENCES notes (id))",
        "CREATE TABLE open (tenant text NOT NULL, id serial)",
        "ALTER TABLE notes DISABLE ROW LEVEL SECURITY",
        "ALTER TABLE notes DROP COLUMN tenant CASCADE",
        "SELECT 1",
        "CREATE FUNCTION f() RETURNS int LANGUAGE sql AS 'SELECT 1'",
    ];

    for statements in hostile {
        let outcome = env
            .sql
            .migrate(NOTES, &[migration(1, SCHEMA), migration(2, statements)])
            .await;
        assert!(outcome.is_err(), "accepted: {statements}");
    }

    let applied: i64 = sqlx::query_scalar("SELECT count(*) FROM plugin_sql_migrations")
        .fetch_one(&env.cloud.db)
        .await
        .unwrap();
    assert_eq!(applied, 1);
    let lines = env.notes(&[&["x", ADD, "t:still works"]]).await;
    assert_eq!(lines, ["ok:1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_migration_leaves_everything_as_before() {
    let env = Env::migrated().await;
    env.notes(&[&["x", ADD, "t:old"]]).await;
    let second = "ALTER TABLE notes ADD COLUMN done boolean NOT NULL DEFAULT false;
        INSERT INTO notes (title) VALUES ('no tenant here')";

    let outcome = env
        .sql
        .migrate(NOTES, &[migration(1, SCHEMA), migration(2, second)])
        .await;

    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(env.titles("main").await, "ok:old");
    let lines = env.notes(&[&["q", "SELECT done FROM notes"]]).await;
    assert!(lines[0].starts_with("err:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn migrations_run_once_also_when_started_twice() {
    let env = Env::new().await;
    let second = "UPDATE notes SET title = upper(title);
        ALTER TABLE notes ADD COLUMN done boolean NOT NULL DEFAULT false";
    let first = [migration(1, SCHEMA)];
    env.sql.migrate(NOTES, &first).await.unwrap();
    env.notes(&[&["x", ADD, "t:a"]]).await;
    env.run(NOTES, env.ada, "beta", &[&["x", ADD, "t:b"]]).await;
    let both = [migration(1, SCHEMA), migration(2, second)];

    let (left, right) = tokio::join!(env.sql.migrate(NOTES, &both), env.sql.migrate(NOTES, &both));

    left.unwrap();
    right.unwrap();
    env.sql.migrate(NOTES, &both).await.unwrap();
    assert_eq!(env.titles("main").await, "ok:A");
    assert_eq!(env.titles("beta").await, "ok:B");
    let changed = [migration(1, "CREATE TABLE other (tenant text NOT NULL)")];
    assert!(matches!(
        env.sql.migrate(NOTES, &changed).await,
        Err(CapabilityError::Conflict(_))
    ));
}
