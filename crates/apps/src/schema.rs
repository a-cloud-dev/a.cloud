use std::borrow::Cow;

use acloud_base::Db;
use acloud_people::By;
use acloud_store::{Migration, Plan, Result, Stores};
use serde_json::Value;
use sqlx::PgConnection;

use super::door::enter;

const INTERFACE: &str = "acloud:platform/sql";

#[derive(Clone, Copy)]
pub enum Schema<'a> {
    Package {
        manifest: &'a Value,
        migrations: &'a [Migration],
    },
    Staged {
        digest: &'a str,
    },
}

struct Release<'a> {
    migrations: Cow<'a, [Migration]>,
    compatible_from: Option<i64>,
    needs_store: bool,
}

impl<'a> Release<'a> {
    fn new(manifest: &Value, migrations: Cow<'a, [Migration]>) -> Self {
        Self {
            compatible_from: manifest["database"]["compatible_from"].as_i64(),
            needs_store: declares_sql(manifest) || !migrations.is_empty(),
            migrations,
        }
    }

    async fn of(db: &Db, app: &str, schema: Schema<'a>) -> Result<Self> {
        match schema {
            Schema::Package {
                manifest,
                migrations,
            } => Ok(Self::new(manifest, Cow::Borrowed(migrations))),
            Schema::Staged { digest } => {
                let mut c = db.connection().await?;
                let (manifest, migrations) = staged(&mut c, app, digest).await?;
                Ok(Self::new(&manifest, Cow::Owned(migrations)))
            }
        }
    }

    fn plan(&self) -> Result<Plan<'_>> {
        Plan::new(&self.migrations, self.compatible_from)
    }
}

pub async fn planned(
    stores: &Stores,
    db: &Db,
    app: &str,
    schema: Schema<'_>,
) -> Result<Vec<Migration>> {
    let release = Release::of(db, app, schema).await?;
    stores.check(app, &release.plan()?).await
}

pub async fn prepare(
    stores: &Stores,
    db: &Db,
    (app, schema): (&str, Schema<'_>),
    by: &By<'_>,
) -> Result<()> {
    permitted(db, app, by).await?;
    let release = Release::of(db, app, schema).await?;
    if !release.needs_store && !stores.exists(app).await? {
        return Ok(());
    }
    let plan = release.plan()?;
    permitted(db, app, by).await?;
    stores.migrate(app, &plan).await
}

async fn permitted(db: &Db, app: &str, by: &By<'_>) -> Result<()> {
    let mut tx = db.begin();
    enter(tx.conn().await?, app, by).await?;
    Ok(())
}

fn declares_sql(manifest: &Value) -> bool {
    manifest["capabilities"]["scopes"]
        .as_array()
        .is_some_and(|scopes| scopes.iter().any(|scope| scope == INTERFACE))
}

async fn staged(c: &mut PgConnection, app: &str, digest: &str) -> Result<(Value, Vec<Migration>)> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT number, name, statements FROM plugin_component_migrations
         WHERE plugin_id = $1 AND digest = $2 ORDER BY number",
    )
    .bind(app)
    .bind(digest)
    .fetch_all(&mut *c)
    .await?;
    let manifest = sqlx::query_scalar(
        "SELECT manifest_json FROM plugin_component_artifacts
         WHERE plugin_id = $1 AND digest = $2",
    )
    .bind(app)
    .bind(digest)
    .fetch_one(c)
    .await?;
    let migrations = rows
        .into_iter()
        .map(|(number, name, statements)| Migration {
            number,
            name,
            statements,
        })
        .collect();
    Ok((manifest, migrations))
}
