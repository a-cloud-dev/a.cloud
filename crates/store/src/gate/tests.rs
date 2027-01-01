use super::{expression, migration, statement};

fn assert_refused(statements: &[&str]) {
    for text in statements {
        assert!(statement(text).is_err(), "accepted: {text}");
    }
}

#[test]
fn other_statement_kinds_are_refused() {
    assert_refused(&[
        "NOTIFY news, 'x'",
        "LISTEN news",
        "UNLISTEN *",
        "COPY notes TO STDOUT",
        "COPY notes TO PROGRAM 'id'",
        "SET ROLE postgres",
        "SET acloud.tenant = 'b'",
        "RESET ROLE",
        "SET SESSION AUTHORIZATION postgres",
        "DO $$ BEGIN END $$",
        "CALL refresh()",
        "BEGIN",
        "COMMIT",
        "PREPARE p AS SELECT 1",
        "EXPLAIN ANALYZE SELECT 1",
        "CREATE TABLE t (tenant text)",
        "DROP TABLE notes",
        "TRUNCATE notes",
        "GRANT SELECT ON notes TO public",
        "LOCK TABLE notes",
        "VACUUM",
        "SHOW search_path",
        "SELECT * INTO copy FROM notes",
    ]);
}

#[test]
fn more_than_one_statement_and_comments_are_refused() {
    assert_refused(&[
        "SELECT 1; SELECT 2",
        "SELECT 1;",
        "SELECT 1 -- ; NOTIFY a",
        "SELECT /* hidden */ 1",
        "SELECT pg_sleep/**/(1)",
        "SELECT '\\'; NOTIFY a; --'",
        "SELECT E'a'",
        "SELECT U&\"\\0070g_sleep\"(1)",
        "SELECT $$x$$",
    ]);
}

#[test]
fn functions_outside_the_allowlist_are_refused_however_they_are_written() {
    assert_refused(&[
        "SELECT set_config('a.b', 'c', false)",
        "SELECT SET_CONFIG('a.b', 'c', false)",
        "SELECT \"set_config\"('a.b', 'c', false)",
        "SELECT pg_catalog.set_config('a.b', 'c', false)",
        "SELECT pg_sleep(10)",
        "SELECT \"pg_sleep\" (10)",
        "SELECT public.count(1)",
        "SELECT pg_advisory_lock(1)",
        "SELECT pg_try_advisory_xact_lock(1)",
        "SELECT pg_read_file('/etc/passwd')",
        "SELECT lo_import('/etc/passwd')",
        "SELECT dblink('dbname=x', 'SELECT 1')",
        "SELECT query_to_xml('SELECT 1', true, true, '')",
        "SELECT current_setting('a.b')",
        "SELECT version()",
        "SELECT * FROM generate_series(1, 1000000000)",
        "WITH a AS (SELECT set_config('a.b', 'c', true)) SELECT * FROM a",
        "WITH a AS (SELECT 1) SELECT pg_sleep(1) FROM a",
        "SELECT (SELECT pg_sleep(1))",
        "SELECT CASE WHEN true THEN pg_sleep(1) END",
        "INSERT INTO notes (id) VALUES (1) RETURNING set_config('a.b', 'c', false)",
        "UPDATE notes SET id = pg_sleep(1)",
        "DELETE FROM notes WHERE pg_sleep(1) IS NULL",
    ]);
}

#[test]
fn operators_casts_catalogs_and_other_schemas_are_refused() {
    assert_refused(&[
        "SELECT 1 OPERATOR(pg_catalog.+) 1",
        "SELECT 'users'::regclass",
        "SELECT CAST('pg_sleep' AS regproc)",
        "SELECT 'x'::\"regclass\"",
        "SELECT CAST('users' AS pg_catalog.regclass)",
        "SELECT * FROM pg_roles",
        "SELECT * FROM information_schema.tables",
        "SELECT * FROM public.users",
        "SELECT * FROM acloud_plugin_host.record_migration",
        "SELECT acloud_plugin_host.tenant()",
        "SELECT acloud_plugin_host.emit($1, $2)",
        "SELECT acloud_plugin_host.apply($1)",
        "SELECT acloud_plugin_host.put($1, $2, $3, $4)",
    ]);
}

#[test]
fn ordinary_statements_pass_and_writes_are_recognised() {
    for text in [
        "SELECT id, lower(title) FROM notes WHERE id = $1",
        "SELECT count(*) FROM notes",
        "SELECT CAST($1 AS uuid), now()",
        "WITH recent AS (SELECT id FROM notes) SELECT * FROM recent",
    ] {
        assert!(!statement(text).unwrap().writes, "{text}");
    }
    for text in [
        "INSERT INTO notes (id, title) VALUES ($1, $2) RETURNING id",
        "UPDATE notes SET title = $1 WHERE id IN (SELECT id FROM notes)",
        "DELETE FROM notes WHERE id = $1",
        "WITH gone AS (DELETE FROM notes RETURNING id) SELECT * FROM gone",
    ] {
        assert!(statement(text).unwrap().writes, "{text}");
    }
}

#[test]
fn migrations_stay_inside_their_schema() {
    for text in [
        "CREATE FUNCTION f() RETURNS int LANGUAGE sql AS 'select 1'",
        "CREATE EXTENSION dblink",
        "CREATE SCHEMA other",
        "CREATE ROLE other",
        "CREATE VIEW v AS SELECT 1",
        "CREATE TRIGGER t BEFORE INSERT ON notes EXECUTE FUNCTION f()",
        "CREATE TABLE public.t (tenant text)",
        "ALTER TABLE users OWNER TO other",
        "DROP SCHEMA other CASCADE",
        "GRANT SELECT ON notes TO public",
        "SET ROLE postgres",
        "RESET ROLE",
        "CREATE TABLE t (tenant text, x int DEFAULT pg_sleep(1))",
        "CREATE TABLE t (tenant text CHECK (set_config('a.b', tenant, false) = ''))",
        "CREATE INDEX i ON notes (pg_sleep(1))",
        "INSERT INTO users SELECT * FROM public.users",
        "DO $$ BEGIN END $$",
        "CREATE TABLE t (tenant text); NOTIFY x",
    ] {
        assert!(migration(text).is_err(), "accepted: {text}");
    }
    let schema = "CREATE TABLE notes (tenant text NOT NULL, id bigint GENERATED ALWAYS AS
        IDENTITY, title varchar(200) DEFAULT '', PRIMARY KEY (tenant, id));
        CREATE INDEX notes_title ON notes (tenant, lower(title));
        ALTER TABLE notes ADD COLUMN done boolean NOT NULL DEFAULT false;";

    assert_eq!(migration(schema).unwrap().len(), 3);
}

#[test]
fn stored_expressions_are_held_to_the_same_functions() {
    assert!(expression("(length(title) < 10)").is_ok());
    assert!(expression("pg_sleep((1)::double precision)").is_err());
    assert!(expression("nextval('notes_id_seq'::regclass)").is_err());
}

#[test]
fn a_very_deep_statement_cannot_exhaust_a_worker_stack() {
    let deep = [
        format!("SELECT 1{}", "+1".repeat(16_000)),
        format!("SELECT {}1{}", "(".repeat(16_000), ")".repeat(16_000)),
        format!("SELECT {}true", "NOT ".repeat(8_000)),
        format!("SELECT 1{}", " UNION SELECT 1".repeat(2_000)),
        format!("SELECT 1 WHERE {}true", "true AND ".repeat(3_000)),
    ];
    let worker = std::thread::Builder::new().stack_size(2 * 1024 * 1024);

    let ran = worker.spawn(move || {
        for text in deep {
            let _ = statement(&text);
        }
    });

    assert!(ran.is_ok_and(|thread| thread.join().is_ok()));
}

#[test]
fn a_function_with_a_column_list_is_not_a_common_table() {
    for text in [
        "SELECT * FROM notes, dblink('x', 'y') AS (a int)",
        "SELECT * FROM notes, dblink('x', 'y') AS t(a int)",
        "SELECT * FROM notes, LATERAL dblink('x', 'y') AS (a int)",
        "SELECT 1, dblink(1) AS (SELECT 1)",
        "WITH a AS (SELECT 1) SELECT * FROM a, dblink('x') AS (a int)",
        "SELECT * FROM (SELECT 1) b, json_to_record('{}') AS (a int)",
    ] {
        assert!(statement(text).is_err(), "{text}");
    }
}

#[derive(serde::Deserialize)]
struct Queries {
    reads: Vec<String>,
    writes: Vec<String>,
    refused: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Texts {
    accepted: Vec<String>,
    refused: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Conformance {
    queries: Queries,
    migrations: Texts,
    expressions: Texts,
}

fn listed() -> Conformance {
    toml::from_str(include_str!("conformance.toml")).unwrap()
}

fn assert_each(texts: &[String], holds: impl Fn(&str) -> bool) {
    for text in texts {
        assert!(holds(text), "{text}");
    }
}

#[test]
fn the_queries_the_sdk_tests_against_hold_here_too() {
    let queries = listed().queries;

    assert_each(
        &queries.reads,
        |text| matches!(statement(text), Ok(c) if !c.writes),
    );
    assert_each(
        &queries.writes,
        |text| matches!(statement(text), Ok(c) if c.writes),
    );
    assert_each(&queries.refused, |text| statement(text).is_err());
}

#[test]
fn the_migrations_and_expressions_the_sdk_tests_against_hold_here_too() {
    let list = listed();

    assert_each(&list.migrations.accepted, |text| migration(text).is_ok());
    assert_each(&list.migrations.refused, |text| migration(text).is_err());
    assert_each(&list.expressions.accepted, |text| expression(text).is_ok());
    assert_each(&list.expressions.refused, |text| expression(text).is_err());
}
