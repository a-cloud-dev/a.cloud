use std::collections::BTreeMap;

use acloud_base::audit::append;
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx};
use acloud_people::{Administrator, By};
use sqlx::PgConnection;
use url::Url;

const SET: &str = "UPDATE plugin_registries
    SET token_sealed = $3, token_set_at = $4, token_set_by = $5, etag = ''
    WHERE id = $1 AND url = $2 RETURNING name";

const FORGET: &str = "UPDATE plugin_registries r
    SET token_sealed = NULL, token_set_at = NULL, token_set_by = NULL, etag = ''
    FROM (SELECT id, token_sealed FROM plugin_registries WHERE id = $1 FOR UPDATE) before
    WHERE r.id = before.id RETURNING r.name, before.token_sealed IS NOT NULL";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct TokenMark {
    pub set_at: i64,
    pub set_by: Option<String>,
}

pub async fn set_token(
    tx: &mut Tx,
    (id, url): (&str, &str),
    sealed: &str,
    by: &By<'_>,
) -> Result<()> {
    let c = tx.conn().await?;
    let operator = by.administering(c).await?;
    let name: Option<String> = sqlx::query_scalar(SET)
        .bind(id)
        .bind(url)
        .bind(sealed)
        .bind(unix_now())
        .bind(operator.id())
        .fetch_optional(&mut *c)
        .await?;
    let name = name.ok_or(Error::NotFound)?;
    let event = operator
        .event("admin.registry.token_set")
        .about("registry", id, &name);
    append(c, &[event]).await
}

pub async fn forget_token(tx: &mut Tx, id: &str, by: &By<'_>) -> Result<()> {
    let c = tx.conn().await?;
    let operator = by.administering(c).await?;
    forget(c, id, operator).await
}

pub(super) async fn forget(c: &mut PgConnection, id: &str, by: Administrator<'_>) -> Result<()> {
    let found: Option<(String, bool)> = sqlx::query_as(FORGET)
        .bind(id)
        .fetch_optional(&mut *c)
        .await?;
    let (name, had_one) = found.ok_or(Error::NotFound)?;
    if !had_one {
        return Ok(());
    }
    let event = by
        .event("admin.registry.token_remove")
        .about("registry", id, &name);
    append(c, &[event]).await
}

pub async fn sealed_token(c: &mut PgConnection, (id, url): (&str, &str)) -> Result<Option<String>> {
    let kept: Option<(String, String)> = sqlx::query_as(
        "SELECT url, token_sealed FROM plugin_registries
         WHERE id = $1 AND token_sealed IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(c)
    .await?;
    Ok(kept
        .filter(|(home, _)| is_same_place(home, url))
        .map(|(_, sealed)| sealed))
}

pub async fn token_marks(c: &mut PgConnection) -> Result<BTreeMap<String, TokenMark>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        id: String,
        #[sqlx(flatten)]
        mark: TokenMark,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT r.id, coalesce(r.token_set_at, 0) AS set_at, u.display_name AS set_by
         FROM plugin_registries r LEFT JOIN users u ON u.id = r.token_set_by
         WHERE r.token_sealed IS NOT NULL",
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.mark)).collect())
}

pub(super) fn is_same_place(before: &str, after: &str) -> bool {
    match (Url::parse(before), Url::parse(after)) {
        (Ok(before), Ok(after)) => before.origin() == after.origin(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_same_place;

    #[test]
    fn a_place_is_scheme_host_and_port() {
        let home = "https://apps.example/index.json";
        for same in [
            "https://apps.example/other/index.json",
            "https://APPS.example:443/",
        ] {
            assert!(is_same_place(home, same), "{same}");
        }
        for other in [
            "http://apps.example/index.json",
            "https://apps.example:8443/index.json",
            "https://apps.example.org/index.json",
            "https://example/index.json",
            "nonsense",
        ] {
            assert!(!is_same_place(home, other), "{other}");
        }
        assert!(!is_same_place("nonsense", "nonsense"));
    }
}
