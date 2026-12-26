use super::*;

fn breaking(statements: &str) -> bool {
    let migration = Migration {
        number: 2,
        name: "change".into(),
        statements: statements.into(),
    };
    first_breaking(&[&migration]).unwrap().is_some()
}

#[test]
fn what_only_adds_leaves_the_running_version_working() {
    for statements in [
        "ALTER TABLE notes ADD COLUMN done boolean NOT NULL DEFAULT false",
        "ALTER TABLE notes ADD COLUMN done boolean",
        "ALTER TABLE notes ALTER COLUMN title DROP NOT NULL",
        "CREATE INDEX notes_title ON notes (title)",
        "CREATE TABLE more (tenant text NOT NULL, a text);
         CREATE UNIQUE INDEX more_a ON more (a);
         ALTER TABLE more ADD COLUMN b text NOT NULL",
        "UPDATE notes SET title = 'x'",
    ] {
        assert!(!breaking(statements), "{statements}");
    }
}

#[test]
fn what_removes_or_tightens_breaks_the_running_version() {
    for statements in [
        "DROP TABLE notes",
        "DROP INDEX notes_title",
        "ALTER TABLE notes DROP COLUMN title",
        "ALTER TABLE notes RENAME COLUMN title TO name",
        "ALTER TABLE notes RENAME TO other",
        "ALTER TABLE notes ADD COLUMN done boolean NOT NULL",
        "ALTER TABLE notes ADD COLUMN code text UNIQUE",
        "ALTER TABLE notes ALTER COLUMN title SET NOT NULL",
        "ALTER TABLE notes ALTER COLUMN title TYPE varchar(10)",
        "ALTER TABLE notes ADD CONSTRAINT short CHECK (length(title) < 9)",
        "CREATE UNIQUE INDEX notes_title ON notes (title)",
        "CREATE TABLE IF NOT EXISTS notes (tenant text NOT NULL);
         ALTER TABLE notes DROP COLUMN title",
        "CREATE TABLE IF NOT EXISTS notes (tenant text NOT NULL);
         CREATE UNIQUE INDEX notes_title ON notes (title)",
    ] {
        assert!(breaking(statements), "{statements}");
    }
}
