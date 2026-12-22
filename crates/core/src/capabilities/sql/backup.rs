use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use sqlx::{PgConnection, PgPool};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::migrate::{Migration, replay};
use super::roles::{Store, fresh, owner_statements, run};
use crate::backup::TableEntry;
use crate::{Error, Result};

const CHUNK: usize = 1 << 20;
const REPLAY_TIMEOUT: Duration = Duration::from_secs(600);

const TABLES: &str = "SELECT s.schema_name, c.relname::text
    FROM plugin_sql_schemas s
    JOIN pg_namespace n ON n.nspname = s.schema_name
    JOIN pg_class c ON c.relnamespace = n.oid AND c.relkind = 'r'
    ORDER BY s.schema_name, c.relname";

const IDENTITIES: &str = "SELECT n.nspname::text, c.relname::text, a.attname::text
    FROM pg_attribute a
    JOIN pg_class c ON c.oid = a.attrelid
    JOIN pg_namespace n ON n.oid = c.relnamespace
    JOIN plugin_sql_schemas s ON s.schema_name = n.nspname
    WHERE a.attidentity <> '' AND NOT a.attisdropped";

fn file_of(dir: &Path, name: &str) -> PathBuf {
    crate::backup::table_path(dir, name)
}

fn quoted(name: &str) -> Result<String> {
    let parts: Vec<&str> = name.split('.').collect();
    let is_plain = |part: &&str| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    match parts.as_slice() {
        [schema, table] if parts.iter().all(is_plain) => Ok(format!("\"{schema}\".\"{table}\"")),
        _ => Err(Error::invalid("backup", "unexpected plugin table name")),
    }
}

async fn dump_table(connection: &mut PgConnection, dir: &Path, name: &str) -> Result<TableEntry> {
    let table = quoted(name)?;
    let mut file = tokio::fs::File::create(file_of(dir, name)).await?;
    let mut hasher = blake3::Hasher::new();
    let mut bytes = 0_u64;
    let statement = format!("COPY {table} TO STDOUT (FORMAT binary)");
    let mut stream = connection.copy_out_raw(statement.as_str()).await?;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        bytes += u64::try_from(chunk.len()).unwrap_or(0);
        file.write_all(&chunk).await?;
    }
    drop(stream);
    file.sync_all().await?;
    let rows: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
        .fetch_one(connection)
        .await?;
    Ok(TableEntry {
        name: name.to_owned(),
        rows,
        bytes,
        blake3: hasher.finalize().to_hex().to_string(),
    })
}

pub async fn dump_plugin_tables(
    connection: &mut PgConnection,
    dir: &Path,
) -> Result<Vec<TableEntry>> {
    sqlx::query("SET LOCAL row_security = off")
        .execute(&mut *connection)
        .await?;
    let names: Vec<(String, String)> = sqlx::query_as(TABLES).fetch_all(&mut *connection).await?;
    let mut tables = Vec::with_capacity(names.len());
    for (schema, table) in names {
        tables.push(dump_table(connection, dir, &format!("{schema}.{table}")).await?);
    }
    Ok(tables)
}

async fn load_table(connection: &mut PgConnection, dir: &Path, entry: &TableEntry) -> Result<()> {
    let table = quoted(&entry.name)?;
    let mut file = tokio::fs::File::open(file_of(dir, &entry.name)).await?;
    let statement = format!("COPY {table} FROM STDIN (FORMAT binary)");
    let mut copy = connection.copy_in_raw(statement.as_str()).await?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        copy.send(&buffer[..read]).await?;
    }
    if hasher.finalize().to_hex().as_str() != entry.blake3 {
        copy.abort("the file is corrupt").await?;
        return Err(Error::invalid(
            "backup",
            format!("table {} is corrupt", entry.name),
        ));
    }
    copy.finish().await?;
    Ok(())
}

async fn load_data(db: &PgPool, dir: &Path, entries: &[TableEntry]) -> Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("SET LOCAL session_replication_role = replica")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SET LOCAL statement_timeout = 0")
        .execute(&mut *tx)
        .await?;
    let names: Vec<(String, String)> = sqlx::query_as(TABLES).fetch_all(&mut *tx).await?;
    for (schema, table) in names {
        let table = quoted(&format!("{schema}.{table}"))?;
        sqlx::query(&format!("TRUNCATE {table} CASCADE"))
            .execute(&mut *tx)
            .await?;
    }
    for entry in entries {
        load_table(&mut tx, dir, entry).await?;
    }
    let identities: Vec<(String, String, String)> =
        sqlx::query_as(IDENTITIES).fetch_all(&mut *tx).await?;
    for (schema, table, column) in identities {
        let table = quoted(&format!("{schema}.{table}"))?;
        sqlx::query(&format!(
            "SELECT setval(pg_get_serial_sequence('{table}', '{column}'), \
             GREATEST((SELECT COALESCE(max(\"{column}\"), 0) FROM {table}), 1), \
             (SELECT count(*) > 0 FROM {table}))"
        ))
        .fetch_one(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn recreate(db: &PgPool, plugin: &str) -> Result<Store> {
    let mut tx = db.begin().await?;
    let store: Store = sqlx::query_as(
        "UPDATE plugin_sql_schemas SET owner_role = $2, migrator_role = $3 WHERE plugin_id = $1
         RETURNING authority, schema_name, owner_role, migrator_role",
    )
    .bind(plugin)
    .bind(fresh("acl_o_"))
    .bind(fresh("acl_m_"))
    .fetch_one(&mut *tx)
    .await?;
    run(&mut tx, &owner_statements(&store)).await?;
    tx.commit().await?;
    Ok(store)
}

async fn migrations_of(db: &PgPool, plugin: &str) -> Result<Vec<Migration>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT number, name, statements FROM plugin_sql_migrations
         WHERE plugin_id = $1 ORDER BY number",
    )
    .bind(plugin)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(number, name, statements)| Migration {
            number,
            name,
            statements,
        })
        .collect())
}

pub async fn restore_plugin_tables(db: &PgPool, dir: &Path, entries: &[TableEntry]) -> Result<()> {
    sqlx::query("DELETE FROM plugin_sql_logins")
        .execute(db)
        .await?;
    let plugins: Vec<String> =
        sqlx::query_scalar("SELECT plugin_id FROM plugin_sql_schemas ORDER BY plugin_id")
            .fetch_all(db)
            .await?;
    for plugin in plugins {
        let store = recreate(db, &plugin).await?;
        let migrations = migrations_of(db, &plugin).await?;
        replay(db, &store, &migrations, REPLAY_TIMEOUT.as_millis())
            .await
            .map_err(|error| Error::invalid("backup", format!("the store of {plugin}: {error}")))?;
    }
    load_data(db, dir, entries).await
}
