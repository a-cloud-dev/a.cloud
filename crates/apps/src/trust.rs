use acloud_base::secret::unix_now;
use acloud_base::{Result, Tx};
use acloud_people::{Administrator, By};
use acloud_rights::audit::record_by;
use serde_json::json;
use sqlx::PgConnection;

use super::door::{Named, enter_source};
use super::error::ComponentError;
use super::model::is_registry_key;
use super::runs::leave_alone;

const DISTRUST: &str = "INSERT INTO plugin_distrusted (authority, decided_at, decided_by)
    VALUES ($1, $2, $3) ON CONFLICT (authority) DO NOTHING";
const TRUST_AGAIN: &str = "DELETE FROM plugin_distrusted WHERE authority = $1";
const DISTRUSTED: &str = "SELECT coalesce((SELECT r.name FROM plugin_registries r
        WHERE lower(trim(r.public_key_ed25519)) = d.authority ORDER BY r.name LIMIT 1), d.authority)
    FROM plugin_distrusted d WHERE d.authority = $1";

#[derive(Clone, Copy)]
pub enum Trust<'a> {
    Authority(&'a str),
    Registry(&'a str),
}

pub async fn trust(
    tx: &mut Tx,
    whom: Trust<'_>,
    trusted: bool,
    by: &By<'_>,
) -> std::result::Result<(), ComponentError> {
    let c = tx.conn().await?;
    let named = match whom {
        Trust::Authority(key) => Named { source: "", key },
        Trust::Registry(source) => Named { source, key: "" },
    };
    let entered = enter_source(c, named, by).await?;
    if trusted {
        entered.require_approval(|| named.source_or_key().to_owned())?;
    }
    let key;
    let authority = match whom {
        Trust::Authority(authority) => authority,
        Trust::Registry(registry) => {
            key = key_of(c, registry, trusted).await?;
            &key
        }
    };
    if entered.is_manager() {
        if trusted {
            require_not_distrusted(c, authority).await?;
        }
    } else {
        decide(c, authority, trusted, entered.by).await?;
        let decided = Named {
            key: authority,
            ..named
        };
        leave_alone(c, decided).await?;
    }
    Ok(change_trust(c, authority, trusted, entered.by).await?)
}

async fn key_of(c: &mut PgConnection, registry: &str, trusted: bool) -> Result<String> {
    let source: Option<(String, bool)> = sqlx::query_as(
        "SELECT public_key_ed25519, enabled FROM plugin_registries WHERE id = $1 FOR SHARE",
    )
    .bind(registry)
    .fetch_optional(c)
    .await?;
    let (key, enabled) = source.ok_or(acloud_base::Error::NotFound)?;
    let key = key.trim().to_ascii_lowercase();
    if (trusted && !enabled) || !is_registry_key(&key) {
        return Err(acloud_base::Error::invalid(
            "registry",
            "an enabled source with an Ed25519 key is required",
        ));
    }
    Ok(key)
}

async fn decide(
    c: &mut PgConnection,
    authority: &str,
    trusted: bool,
    by: Administrator<'_>,
) -> Result<()> {
    let authority = authority.trim().to_ascii_lowercase();
    if trusted {
        sqlx::query(TRUST_AGAIN).bind(authority).execute(c).await?;
        return Ok(());
    }
    sqlx::query(DISTRUST)
        .bind(authority)
        .bind(unix_now())
        .bind(by.id())
        .execute(c)
        .await?;
    Ok(())
}

async fn require_not_distrusted(
    c: &mut PgConnection,
    authority: &str,
) -> std::result::Result<(), ComponentError> {
    let name: Option<String> = sqlx::query_scalar(DISTRUSTED)
        .bind(authority.trim().to_ascii_lowercase())
        .fetch_optional(c)
        .await?;
    name.map_or(Ok(()), |name| Err(ComponentError::Distrusted { name }))
}

async fn change_trust(
    tx: &mut PgConnection,
    authority: &str,
    trusted: bool,
    by: Administrator<'_>,
) -> Result<()> {
    let changed = sqlx::query(
        "INSERT INTO plugin_component_authorities (id, trusted) VALUES ($1, $2)
         ON CONFLICT (id) DO UPDATE SET trusted = excluded.trusted,
             generation = plugin_component_authorities.generation + 1
         WHERE plugin_component_authorities.trusted <> excluded.trusted",
    )
    .bind(authority)
    .bind(trusted)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        != 0;
    if changed {
        let action = if trusted {
            "component.trust"
        } else {
            "component.distrust"
        };
        record_by(tx, by, action, authority, json!({})).await?;
    }
    Ok(())
}

pub async fn trusts(c: &mut PgConnection, authority: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plugin_component_authorities WHERE id = $1 AND trusted)",
    )
    .bind(authority)
    .fetch_one(c)
    .await?)
}
