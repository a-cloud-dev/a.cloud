use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx};
use futures_util::TryStreamExt;
use sqlx::PgConnection;

const LIST: &str = include_str!("../sql/properties/list.sql");
const ACCESS: &str = include_str!("../sql/properties/access.sql");
const SET: &str = include_str!("../sql/properties/set.sql");
const REMOVE: &str = include_str!("../sql/properties/remove.sql");
const USED: &str = include_str!("../sql/properties/used.sql");
const ONE_AT_A_TIME: &str = "SELECT pg_advisory_xact_lock($1, ($2 % 2147483647)::int)";
const LOCK_SPACE: i32 = 0x7072_6f70;
const MAX_PER_NODE: i64 = 100;
pub const MAX_VALUE_BYTES: usize = 64 * 1024;
pub const MAX_BYTES_PER_PERSON: i64 = 32 * 1024 * 1024;
const MAX_BYTES_AT_ONCE: usize = 16 * 1024 * 1024;
const MAX_NAME_BYTES: usize = 255;
const MAX_NAMESPACE_BYTES: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub namespace: String,
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Set(Property),
    Remove { namespace: String, name: String },
}

pub async fn list(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    nodes: &[i64],
) -> Result<HashMap<i64, Vec<Property>>> {
    let mut rows = sqlx::query_as::<_, (i64, String, String, String)>(LIST)
        .bind(ctx.require_person()?)
        .bind(nodes)
        .fetch(c);
    let mut found: HashMap<i64, Vec<Property>> = HashMap::new();
    let mut bytes = 0;
    while let Some((node, namespace, name, value)) = rows.try_next().await? {
        bytes += namespace.len() + name.len() + value.len();
        if bytes > MAX_BYTES_AT_ONCE {
            return Err(Error::QuotaExceeded);
        }
        found.entry(node).or_default().push(Property {
            namespace,
            name,
            value,
        });
    }
    Ok(found)
}

pub async fn change(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, changes: &[Change]) -> Result<()> {
    changes.iter().try_for_each(validate)?;
    let person = ctx.require_person()?;
    let c = tx.conn().await?;
    sqlx::query(ONE_AT_A_TIME)
        .bind(LOCK_SPACE)
        .bind(person)
        .execute(&mut *c)
        .await?;
    let reachable: i64 = sqlx::query_scalar(ACCESS)
        .bind(person)
        .bind(node)
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    if reachable == 0 {
        return Err(Error::NotFound);
    }
    for change in changes {
        let query = match change {
            Change::Set(property) => sqlx::query(SET)
                .bind(person)
                .bind(node)
                .bind(&property.namespace)
                .bind(&property.name)
                .bind(&property.value),
            Change::Remove { namespace, name } => sqlx::query(REMOVE)
                .bind(person)
                .bind(node)
                .bind(namespace)
                .bind(name),
        };
        query.execute(&mut *c).await?;
    }
    if !changes.iter().any(|one| matches!(one, Change::Set(_))) {
        return Ok(());
    }
    let (count, bytes): (i64, i64) = sqlx::query_as(USED)
        .bind(person)
        .bind(node)
        .fetch_one(c)
        .await?;
    if count > MAX_PER_NODE || bytes > MAX_BYTES_PER_PERSON {
        return Err(Error::QuotaExceeded);
    }
    Ok(())
}

fn validate(change: &Change) -> Result<()> {
    let Change::Set(property) = change else {
        return Ok(());
    };
    if property.name.is_empty() || property.name.len() > MAX_NAME_BYTES {
        return Err(Error::invalid("property", "use a name of 1 to 255 bytes"));
    }
    if property.namespace.len() > MAX_NAMESPACE_BYTES {
        return Err(Error::invalid("property", "the namespace is too long"));
    }
    if property.value.len() > MAX_VALUE_BYTES {
        return Err(Error::QuotaExceeded);
    }
    Ok(())
}
