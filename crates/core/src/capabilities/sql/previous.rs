use std::collections::HashSet;

use sqlparser::ast::{
    AlterColumnOperation, AlterTableOperation, ColumnDef, ColumnOption, Statement,
};
use sqlx::PgConnection;

use super::gate;
use super::migrate::Migration;
use crate::capabilities::{CapabilityError, CapabilityResult};

const IN_USE: &str = "SELECT EXISTS (
    SELECT 1 FROM plugin_component_scopes s
    JOIN plugin_component_live_members m
        ON m.scope = s.scope AND m.generation = s.active_generation
    WHERE m.plugin_id = $1)";

pub(super) async fn leave_running_version_working(
    connection: &mut PgConnection,
    plugin: &str,
    waiting: &[&Migration],
    compatible_from: Option<i64>,
) -> CapabilityResult<()> {
    let Some(number) = first_breaking(waiting)? else {
        return Ok(());
    };
    let applied: i64 = sqlx::query_scalar(
        "SELECT coalesce(max(number), 0) FROM plugin_sql_migrations WHERE plugin_id = $1",
    )
    .bind(plugin)
    .fetch_one(&mut *connection)
    .await?;
    let is_declared = compatible_from.is_some_and(|floor| floor <= applied);
    if is_declared || !is_in_use(connection, plugin).await? {
        return Ok(());
    }
    Err(CapabilityError::Conflict(format!(
        "migration {number} changes tables the running version still uses. Release a version that \
         no longer uses them first and declare database.compatible_from = {applied}, or switch the \
         plugin off for this update"
    )))
}

async fn is_in_use(connection: &mut PgConnection, plugin: &str) -> CapabilityResult<bool> {
    Ok(sqlx::query_scalar(IN_USE)
        .bind(plugin)
        .fetch_one(connection)
        .await?)
}

fn first_breaking(waiting: &[&Migration]) -> CapabilityResult<Option<i64>> {
    let mut created = HashSet::new();
    for migration in waiting {
        for statement in gate::migration_statements(&migration.statements)? {
            if !keeps_what_exists(&statement, &mut created) {
                return Ok(Some(migration.number));
            }
        }
    }
    Ok(None)
}

fn keeps_what_exists(statement: &Statement, created: &mut HashSet<String>) -> bool {
    match statement {
        Statement::CreateTable(table) => {
            if !table.if_not_exists {
                created.insert(table.name.to_string());
            }
            true
        }
        Statement::CreateIndex(index) => {
            !index.unique || created.contains(&index.table_name.to_string())
        }
        Statement::AlterTable(table) => {
            created.contains(&table.name.to_string()) || table.operations.iter().all(is_addition)
        }
        Statement::Insert(_)
        | Statement::Update(_)
        | Statement::Delete(_)
        | Statement::Query(_) => true,
        _ => false,
    }
}

fn is_addition(operation: &AlterTableOperation) -> bool {
    match operation {
        AlterTableOperation::AddColumn { column_def, .. } => is_optional(column_def),
        AlterTableOperation::AlterColumn { op, .. } => matches!(
            op,
            AlterColumnOperation::DropNotNull | AlterColumnOperation::SetDefault { .. }
        ),
        _ => false,
    }
}

fn is_optional(column: &ColumnDef) -> bool {
    let has = |wanted: fn(&ColumnOption) -> bool| {
        column.options.iter().any(|found| wanted(&found.option))
    };
    let must_be_written = has(|option| matches!(option, ColumnOption::NotNull))
        && !has(|option| matches!(option, ColumnOption::Default(_)));
    let is_limited = has(|option| {
        matches!(
            option,
            ColumnOption::PrimaryKey(_) | ColumnOption::Unique(_) | ColumnOption::Check(_)
        )
    });
    !must_be_written && !is_limited
}

#[cfg(test)]
mod tests {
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
}
