use serde_json::json;
use sqlx::{PgConnection, PgPool};

use acloud_people::{Administrator, By};
use acloud_rights::{Result as CapabilityResult, audit};

const DEFAULTS: &str = "SELECT extension, plugin_id, person_id IS NULL AS is_for_all
    FROM plugin_open_defaults WHERE tenant = $1 AND (person_id = $2 OR person_id IS NULL)";
const DEFAULTS_FOR_ALL: &str = "SELECT extension FROM plugin_open_defaults
    WHERE tenant = $1 AND person_id IS NULL AND plugin_id = $2";
const SET: &str = "INSERT INTO plugin_open_defaults (tenant, person_id, extension, plugin_id)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (tenant, person_id, extension) DO UPDATE SET plugin_id = excluded.plugin_id";
const UNSET: &str = "DELETE FROM plugin_open_defaults
    WHERE tenant = $1 AND person_id IS NOT DISTINCT FROM $2 AND extension = $3
        AND ($4::text IS NULL OR plugin_id = $4)";

const BEGIN: &str = "begin:";

pub fn begin_key(what: &str) -> String {
    format!("{BEGIN}{what}")
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct OpenDefault {
    pub extension: String,
    pub plugin_id: String,
    pub is_for_all: bool,
}

impl OpenDefault {
    pub fn begins(&self) -> Option<&str> {
        self.extension.strip_prefix(BEGIN)
    }
}

#[derive(Clone, Copy)]
pub enum Whose<'a> {
    Person(i64),
    Everyone(&'a By<'a>),
}

impl<'a> Whose<'a> {
    const fn person(self) -> Option<i64> {
        match self {
            Self::Person(id) => Some(id),
            Self::Everyone(_) => None,
        }
    }

    async fn allowed(
        self,
        tx: &mut PgConnection,
    ) -> acloud_base::Result<Option<Administrator<'a>>> {
        match self {
            Self::Person(_) => Ok(None),
            Self::Everyone(by) => by.administering(tx).await.map(Some),
        }
    }
}

#[derive(Clone, Copy)]
pub struct DefaultFor<'a> {
    pub tenant: &'a str,
    pub whose: Whose<'a>,
    pub extension: &'a str,
}

#[derive(Clone)]
pub struct FileOpeners {
    db: PgPool,
}

impl FileOpeners {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn defaults(&self, tenant: &str, person: i64) -> CapabilityResult<Vec<OpenDefault>> {
        Ok(sqlx::query_as(DEFAULTS)
            .bind(tenant)
            .bind(person)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn for_all_of(&self, tenant: &str, plugin: &str) -> CapabilityResult<Vec<String>> {
        Ok(sqlx::query_scalar(DEFAULTS_FOR_ALL)
            .bind(tenant)
            .bind(plugin)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn set(&self, wanted: DefaultFor<'_>, plugin: &str) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        let administrator = wanted.whose.allowed(&mut tx).await?;
        sqlx::query(SET)
            .bind(wanted.tenant)
            .bind(wanted.whose.person())
            .bind(wanted.extension)
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
        record(&mut tx, administrator, (plugin, wanted.extension), true).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn unset(
        &self,
        wanted: DefaultFor<'_>,
        only_of: Option<&str>,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        let administrator = wanted.whose.allowed(&mut tx).await?;
        sqlx::query(UNSET)
            .bind(wanted.tenant)
            .bind(wanted.whose.person())
            .bind(wanted.extension)
            .bind(only_of)
            .execute(&mut *tx)
            .await?;
        record(
            &mut tx,
            administrator,
            (only_of.unwrap_or_default(), wanted.extension),
            false,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

async fn record(
    tx: &mut PgConnection,
    administrator: Option<Administrator<'_>>,
    (plugin, extension): (&str, &str),
    is_set: bool,
) -> CapabilityResult<()> {
    let Some(administrator) = administrator else {
        return Ok(());
    };
    let what = json!({ "extension": extension, "default": is_set });
    let action = "component.open_default";
    audit::record_by(tx, administrator, action, plugin, what).await?;
    Ok(())
}
