use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::migrate::replay;
use crate::names::{MIGRATOR, OWNER, StoreName};
use crate::plan::Migration;
use crate::roles::{Store, owner_statements, run};
use crate::{Error, Result};

const CHUNK: usize = 1 << 20;
const REPLAY_TIMEOUT: Duration = Duration::from_secs(600);

const TABLES: &str = "SELECT s.schema_name, c.relname::text
    FROM plugin_sql_schemas s
    JOIN pg_namespace n ON n.nspname = s.schema_name
    JOIN pg_class c ON c.relnamespace = n.oid AND c.relkind = 'r'
    ORDER BY s.schema_name, c.relname";

const RAISE_IDENTITIES: &str = "SELECT format(
        'SELECT setval(pg_get_serial_sequence(%1$L, %2$L),
         GREATEST((SELECT COALESCE(max(%2$I), 0) FROM %3$I.%4$I), 1),
         (SELECT count(*) > 0 FROM %3$I.%4$I))',
        format('%I.%I', n.nspname, c.relname), a.attname, n.nspname, c.relname)
    FROM pg_attribute a
    JOIN pg_class c ON c.oid = a.attrelid
    JOIN pg_namespace n ON n.oid = c.relnamespace
    JOIN plugin_sql_schemas s ON s.schema_name = n.nspname
    WHERE a.attidentity <> '' AND NOT a.attisdropped";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableEntry {
    pub name: String,
    pub rows: i64,
    pub bytes: u64,
    pub blake3: String,
}

pub struct Checked {
    dir: PathBuf,
    entries: Vec<TableEntry>,
}

fn table_path(dir: &Path, table: &str) -> PathBuf {
    dir.join(format!("{table}.copy"))
}

fn invalid(reason: impl Into<String>) -> Error {
    acloud_base::Error::invalid("backup", reason.into()).into()
}

#[derive(Debug, PartialEq, Eq)]
struct PluginTable {
    schema: StoreName,
    table: String,
}

impl PluginTable {
    fn of(schema: StoreName, table: &str) -> Result<Self> {
        let is_plain = !table.is_empty()
            && table
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if is_plain {
            Ok(Self {
                schema,
                table: table.to_owned(),
            })
        } else {
            Err(unexpected_table())
        }
    }

    fn parse(name: &str) -> Result<Self> {
        let (schema, table) = name.split_once('.').ok_or_else(unexpected_table)?;
        let schema = StoreName::parse(schema).map_err(|_| unexpected_table())?;
        Self::of(schema, table)
    }

    fn name(&self) -> String {
        format!("{}.{}", self.schema, self.table)
    }

    fn quoted(&self) -> String {
        format!("\"{}\".\"{}\"", self.schema, self.table)
    }
}

fn unexpected_table() -> Error {
    invalid("unexpected plugin table name")
}

pub async fn check(dir: &Path, entries: &[TableEntry]) -> Result<Checked> {
    for entry in entries {
        PluginTable::parse(&entry.name)?;
    }
    for entry in entries {
        verify_file(dir, entry).await?;
    }
    Ok(Checked {
        dir: dir.to_owned(),
        entries: entries.to_vec(),
    })
}

async fn verify_file(dir: &Path, entry: &TableEntry) -> Result<()> {
    let mut file = tokio::fs::File::open(table_path(dir, &entry.name)).await?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0_u8; CHUNK];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if hasher.finalize().to_hex().as_str() == entry.blake3 {
        Ok(())
    } else {
        Err(invalid(format!("table {} is corrupt", entry.name)))
    }
}

async fn plugin_tables(connection: &mut PgConnection) -> Result<Vec<PluginTable>> {
    let found: Vec<(StoreName, String)> = sqlx::query_as(TABLES).fetch_all(connection).await?;
    found
        .into_iter()
        .map(|(schema, table)| PluginTable::of(schema, &table))
        .collect()
}

async fn dump_table(
    connection: &mut PgConnection,
    dir: &Path,
    source: &PluginTable,
) -> Result<TableEntry> {
    let (name, table) = (source.name(), source.quoted());
    let mut file = tokio::fs::File::create(table_path(dir, &name)).await?;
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
        name,
        rows,
        bytes,
        blake3: hasher.finalize().to_hex().to_string(),
    })
}

pub async fn dump(connection: &mut PgConnection, dir: &Path) -> Result<Vec<TableEntry>> {
    sqlx::query("SET LOCAL row_security = off")
        .execute(&mut *connection)
        .await?;
    let found = plugin_tables(&mut *connection).await?;
    let mut tables = Vec::with_capacity(found.len());
    for table in &found {
        tables.push(dump_table(connection, dir, table).await?);
    }
    Ok(tables)
}

async fn load_table(
    connection: &mut PgConnection,
    dir: &Path,
    entry: &TableEntry,
    known: &[PluginTable],
) -> Result<()> {
    let target = PluginTable::parse(&entry.name)?;
    if !known.contains(&target) {
        return Err(unexpected_table());
    }
    let table = target.quoted();
    let mut file = tokio::fs::File::open(table_path(dir, &entry.name)).await?;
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
        return Err(invalid(format!("table {} is corrupt", entry.name)));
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
    let known = plugin_tables(&mut tx).await?;
    for table in &known {
        sqlx::query(&format!("TRUNCATE {} CASCADE", table.quoted()))
            .execute(&mut *tx)
            .await?;
    }
    for entry in entries {
        load_table(&mut tx, dir, entry, &known).await?;
    }
    let raises: Vec<String> = sqlx::query_scalar(RAISE_IDENTITIES)
        .fetch_all(&mut *tx)
        .await?;
    for raise in &raises {
        sqlx::query(raise).fetch_one(&mut *tx).await?;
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
    .bind(StoreName::fresh(OWNER).as_str())
    .bind(StoreName::fresh(MIGRATOR).as_str())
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

pub async fn restore(db: &PgPool, checked: Checked) -> Result<()> {
    sqlx::query("DELETE FROM plugin_sql_logins")
        .execute(db)
        .await?;
    let apps: Vec<String> =
        sqlx::query_scalar("SELECT plugin_id FROM plugin_sql_schemas ORDER BY plugin_id")
            .fetch_all(db)
            .await?;
    for app in apps {
        let store = recreate(db, &app).await?;
        let migrations = migrations_of(db, &app).await?;
        replay(db, &store, &migrations, REPLAY_TIMEOUT.as_millis())
            .await
            .map_err(|error| invalid(format!("the store of {app}: {error}")))?;
    }
    load_data(db, &checked.dir, &checked.entries).await
}
