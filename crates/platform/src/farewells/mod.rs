pub(crate) mod wire;

use acloud_base::{Db, Tx};
use acloud_rights::resources::{Left, Settled, settle};
use acloud_rights::{Call, Error, Principal, Result};

use crate::search::indexing::forget_about;

const AT_A_TIME: i64 = 500;

const TOLD: &str = "SELECT (payload -> 'subject' ->> 'id')::bigint FROM plugin_work
    WHERE kind = 'event' AND name = 'person.removed' AND scope = $1 AND tenant = $2
      AND plugin_id = $3 AND payload ->> 'source' = 'platform' AND payload ->> 'id' = $4
      AND claimed_until > (extract(epoch FROM clock_timestamp()) * 1000000)::bigint
      AND failed_at IS NULL
    FOR SHARE";
const DUE: &str = include_str!("../../sql/left_due.sql");

async fn told<'a>(tx: &mut Tx, by: &'a Call, event: &str) -> Result<Left<'a>> {
    if by.principal != Principal::Service(by.plugin.clone()) {
        return Err(Error::Denied);
    }
    let person: Option<i64> = sqlx::query_scalar(TOLD)
        .bind(&by.scope)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .bind(event)
        .fetch_optional(tx.conn().await?)
        .await?;
    let person = person.ok_or(Error::Denied)?;
    Ok(Left { by, person })
}

async fn due(tx: &mut Tx, after: i64, only: Option<i64>) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(DUE)
        .bind(after)
        .bind(only)
        .bind(AT_A_TIME)
        .fetch_all(tx.conn().await?)
        .await?)
}

pub async fn clear_farewells(db: &Db) -> Result<u64> {
    let (mut cleared, mut after, mut failure) = (0, 0, None);
    loop {
        let found = due(&mut db.begin(), after, None).await?;
        for number in &found {
            let settled = match settle_one(db, *number, true).await {
                Err(Error::Conflict(_)) => settle_one(db, *number, false).await,
                settled => settled,
            };
            match settled {
                Ok(is_cleared) => cleared += u64::from(is_cleared),
                Err(error) => {
                    tracing::error!(number, %error, "a thing of a person who is gone stays");
                    failure = Some(error);
                }
            }
        }
        match found.last() {
            Some(last) => after = *last,
            None => return failure.map_or(Ok(cleared), Err),
        }
    }
}

async fn settle_one(db: &Db, number: i64, may_give: bool) -> Result<bool> {
    let mut tx = db.begin();
    if !lock_due(&mut tx, number).await? {
        return Ok(false);
    }
    let settled = settle(tx.conn().await?, number, may_give).await?;
    let is_cleared = match settled {
        Settled::Cleared { tenant, resource } => {
            forget_about(&mut tx, &tenant, &resource).await?;
            true
        }
        Settled::Given | Settled::Open | Settled::Waiting => false,
    };
    tx.commit().await?;
    Ok(is_cleared)
}

async fn lock_due(tx: &mut Tx, number: i64) -> Result<bool> {
    sqlx::query("SELECT 1 FROM plugin_resources WHERE number = $1 FOR UPDATE")
        .bind(number)
        .execute(tx.conn().await?)
        .await?;
    Ok(!due(tx, 0, Some(number)).await?.is_empty())
}
