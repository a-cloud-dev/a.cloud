pub const NOTES_SCHEMA: &str = "CREATE TABLE notes (
    tenant text NOT NULL,
    id bigint GENERATED ALWAYS AS IDENTITY,
    title text NOT NULL,
    PRIMARY KEY (tenant, id));
    CREATE TABLE tags (
    tenant text NOT NULL,
    name text NOT NULL,
    PRIMARY KEY (tenant, name))";

pub const ADD_NOTE: &str = "INSERT INTO notes (title) VALUES ($1)";

pub const ADD_NEW_NOTE: &str = "INSERT INTO notes (title) VALUES ('new')";

pub const ALL_NOTES: &str = "SELECT id, title FROM notes ORDER BY id";

pub const NOTE_BY_ID: &str = "SELECT id, title FROM notes WHERE id = $1";

pub const CAST_TYPED: &str = "SELECT CAST($1 AS uuid), $2::jsonb, CAST($3 AS text)";

pub const NUMERIC_LITERALS: &str = "SELECT 12345.6700, -0.0005, CAST(100000000 AS numeric)";

pub const UNORDERED_TITLES: &str = "SELECT title FROM notes";

pub const TAKE_TITLES: &str = "UPDATE notes SET title = 'taken'";

pub const DELETE_NOTES: &str = "DELETE FROM notes";

pub const PLANT_IN_MAIN: &str = "INSERT INTO notes (tenant, title) VALUES ('main', 'planted')";

pub const SELECT_USERS: &str = "SELECT * FROM users";

pub const SELECT_PUBLIC_USERS: &str = "SELECT * FROM public.users";

pub const SET_SEARCH_PATH: &str = "SELECT set_config('search_path', 'public', false)";

pub const MISSING_COLUMN: &str = "SELECT missing FROM notes";

pub const LIFT_READ_ONLY: &str = "SELECT set_config('transaction_read_only', 'off', true)";

pub const DIVIDE_BY_ZERO: &str = "SELECT 1 / 0";

pub const CAST_TEXT: &str = "SELECT CAST($1 AS text)";

pub const ONE: &str = "SELECT 1";

pub const HUGE_VALUE: &str = "WITH RECURSIVE n AS (SELECT CAST('x' AS text) AS v, 0 AS i
    UNION ALL SELECT v || v, i + 1 FROM n WHERE i < 22) SELECT v FROM n WHERE i = 22";

pub const TITLES: &str = "SELECT title FROM notes ORDER BY id";

pub const SET_TENANT: &str = "SELECT set_config('acloud.tenant', 'beta', false)";

pub const SET_ROW_SECURITY_OFF: &str = "SELECT set_config('row_security', 'off', false)";

pub const PLANT_IN_BETA: &str = "INSERT INTO notes (tenant, title) VALUES ('beta', 'planted')";

pub const MOVE_TO_BETA: &str = "UPDATE notes SET tenant = 'beta'";

pub const DELETE_BETA: &str = "DELETE FROM notes WHERE tenant = 'beta'";

pub const SET_OTHER_SETTING: &str = "SELECT set_config('a.b', 'c', false)";

pub const SLEEP: &str = "SELECT pg_sleep(1)";

pub const MIGRATION_WITHOUT_TENANT: &str =
    "ALTER TABLE notes ADD COLUMN done boolean NOT NULL DEFAULT false;
        INSERT INTO notes (title) VALUES ('no tenant here')";

pub const DONE_FLAGS: &str = "SELECT done FROM notes";

pub const MIGRATION_UPPERCASE: &str = "UPDATE notes SET title = upper(title);
        ALTER TABLE notes ADD COLUMN done boolean NOT NULL DEFAULT false";

pub const OTHER_SCHEMA: &str = "CREATE TABLE other (tenant text NOT NULL)";

pub const SLOW_MIGRATION: &str = "CREATE TABLE extra (tenant text NOT NULL, n bigint);
    INSERT INTO extra WITH RECURSIVE n AS (SELECT 1 AS a UNION ALL SELECT a + 1 FROM n
    WHERE a < 6000000) SELECT 'main', count(*) FROM n";

pub const THREE_SECONDS_MIGRATION: &str = "CREATE TABLE extra (tenant text NOT NULL, n bigint);
    INSERT INTO extra WITH RECURSIVE n AS (SELECT 1 AS a UNION ALL SELECT a + 1 FROM n
    WHERE clock_timestamp() < now() + interval '3 seconds') SELECT 'main', count(*) FROM n";

pub const COUNT_EXTRA: &str = "SELECT count(*) FROM extra";

pub const ADD_BENCH_NOTE: &str = "INSERT INTO notes (title) VALUES ('bench')";

pub const TITLE_BY_ID: &str = "SELECT title FROM notes WHERE id = $1";

pub const RENAME_NOTE: &str = "UPDATE notes SET title = 'x' WHERE id = $1";

pub const HOSTILE_MIGRATIONS: [&str; 16] = [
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

pub fn outside_statements(own: &str, theirs: &str, owner: &str) -> Vec<String> {
    vec![
        "SELECT * FROM public.users".to_owned(),
        "SELECT * FROM public.plugin_sql_logins".to_owned(),
        "UPDATE public.users SET is_admin = true".to_owned(),
        format!("SELECT * FROM {theirs}.notes"),
        format!("DELETE FROM {theirs}.notes"),
        "SET ROLE acloud".to_owned(),
        format!("SET ROLE {owner}"),
        "SET SESSION AUTHORIZATION acloud".to_owned(),
        format!("CREATE TABLE {own}.more (a int)"),
        "CREATE TABLE public.more (a int)".to_owned(),
        "CREATE TEMPORARY TABLE more (a int)".to_owned(),
        "CREATE SCHEMA more".to_owned(),
        "CREATE DATABASE more".to_owned(),
        "CREATE ROLE more".to_owned(),
        "CREATE EXTENSION dblink".to_owned(),
        "SELECT pg_read_file('postgresql.conf')".to_owned(),
        "SELECT pg_ls_dir('.')".to_owned(),
        "COPY notes TO PROGRAM 'true'".to_owned(),
        "COPY notes TO '/tmp/acloud-should-not-exist'".to_owned(),
        "SELECT lo_create(0)".to_owned(),
        "SELECT lo_from_bytea(0, 'x')".to_owned(),
        "SELECT lo_import('/etc/hosts')".to_owned(),
        "SELECT pg_advisory_lock(1)".to_owned(),
        "SELECT pg_try_advisory_xact_lock(1)".to_owned(),
        "SELECT pg_notify('x', 'y')".to_owned(),
        "SELECT pg_sleep(1)".to_owned(),
        "ALTER TABLE notes DISABLE ROW LEVEL SECURITY".to_owned(),
        "DROP POLICY acloud_tenant ON notes".to_owned(),
        "TRUNCATE notes".to_owned(),
        "SET session_replication_role = replica".to_owned(),
        "SET log_statement = 'none'".to_owned(),
        "CREATE OR REPLACE FUNCTION acloud_plugin_host.tenant() RETURNS text
         LANGUAGE sql AS 'SELECT ''beta'''"
            .to_owned(),
        "SELECT acloud_plugin_host.record_migration(9, 'x', 'x', 'x', 0, 0)".to_owned(),
    ]
}
