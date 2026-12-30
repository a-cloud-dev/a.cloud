pub(crate) mod wire;

use std::collections::BTreeMap;

use acloud_base::notices::{Notice, notify};
use acloud_base::secret::unix_now;
use acloud_base::{Db, Tx};
use acloud_rights::resources::{
    Decision, Ended, HeldFor, LEFT_PER_APP, Left, Resource, Settled, end, lock_answers, settle,
};
use acloud_rights::{Call, Error, Principal, Result};

use crate::search::indexing::forget_about;

const AT_A_TIME: i64 = 500;
const A_DAY: i64 = 24 * 60 * 60;

const TOLD: &str = "SELECT (payload -> 'subject' ->> 'id')::bigint FROM plugin_work
    WHERE kind = 'event' AND name = 'person.removed' AND scope = $1 AND tenant = $2
      AND plugin_id = $3 AND payload ->> 'source' = 'platform' AND payload ->> 'id' = $4
      AND claimed_until > (extract(epoch FROM clock_timestamp()) * 1000000)::bigint
      AND failed_at IS NULL
    FOR SHARE";
const DECIDED: &str = "SELECT payload -> 'subject' ->> 'kind', payload -> 'subject' ->> 'id',
        name = 'thing.handed-over'
    FROM plugin_work
    WHERE kind = 'event' AND name IN ('thing.handed-over', 'thing.deleted')
      AND scope = $1 AND tenant = $2 AND plugin_id = $3
      AND payload ->> 'source' = 'platform' AND payload ->> 'id' = $4
      AND claimed_until > (extract(epoch FROM clock_timestamp()) * 1000000)::bigint
      AND failed_at IS NULL
    FOR SHARE";
const UNANSWERED: &str = "SELECT number FROM plugin_resources_kept
    JOIN plugin_resources r USING (number) JOIN plugins p ON p.id = r.plugin_id
    WHERE decided = 'delete' OR (decided = 'given' AND r.owner_id IS NOT NULL)
    ORDER BY number";
const LOCK: &str = "SELECT 1 FROM plugin_resources WHERE number = $1 FOR UPDATE";
const TELL_AGAIN: &str = "SELECT tell_app_of_decision($1, true)";
const TELL_HELD: &str = include_str!("../../sql/tell_held.sql");
const FULL: &str =
    "UPDATE plugin_work SET payload = payload || jsonb_build_object('full_at', attempts)
    WHERE kind = 'event' AND name = 'person.removed' AND scope = $1 AND tenant = $2
      AND plugin_id = $3 AND payload ->> 'source' = 'platform' AND payload ->> 'id' = $4";
const LANGUAGE: &str = "SELECT language FROM users WHERE id = $1";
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

async fn held_back(tx: &mut Tx, by: &Call, event: &str) -> Result<()> {
    let left = told(tx, by, event).await?;
    let conn = tx.conn().await?;
    left.hold_back(conn).await?;
    sqlx::query(FULL)
        .bind(&by.scope)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .bind(event)
        .execute(conn)
        .await?;
    Ok(())
}

async fn decided(tx: &mut Tx, by: &Call, event: &str) -> Result<(Resource, Decision)> {
    if by.principal != Principal::Service(by.plugin.clone()) {
        return Err(Error::Denied);
    }
    let found: Option<(String, String, bool)> = sqlx::query_as(DECIDED)
        .bind(&by.scope)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .bind(event)
        .fetch_optional(tx.conn().await?)
        .await?;
    let (kind, id, is_given) = found.ok_or(Error::Denied)?;
    let owner = by.plugin.clone();
    let decision = match is_given {
        true => Decision::Given,
        false => Decision::Delete,
    };
    Ok((Resource { owner, kind, id }, decision))
}

async fn settled(tx: &mut Tx, by: &Call, event: &str) -> Result<()> {
    let (thing, decision) = decided(tx, by, event).await?;
    match end(tx.conn().await?, by, &thing, decision).await? {
        Ended::Given { to, name } => tell_receiver(tx, &by.plugin, to, name.as_deref()).await,
        Ended::Deleted => forget_about(tx, &by.tenant, &thing).await,
        Ended::Nothing => Ok(()),
    }
}

async fn tell_receiver(tx: &mut Tx, app: &str, to: i64, name: Option<&str>) -> Result<()> {
    let language: Option<String> = sqlx::query_scalar(LANGUAGE)
        .bind(to)
        .fetch_optional(tx.conn().await?)
        .await?
        .flatten();
    let title = match (language.as_deref(), name) {
        (Some("de"), Some(name)) => format!("„{name}“ gehört jetzt dir"),
        (Some("de"), None) => "Dir gehört jetzt etwas, das diese App aufbewahrt hat".to_owned(),
        (_, Some(name)) => format!("“{name}” now belongs to you"),
        (_, None) => "Something this app kept now belongs to you".to_owned(),
    };
    let notice = Notice {
        app,
        kind: "handed-over",
        title: &title,
        details: BTreeMap::new(),
        href: Some(&format!("/apps/{app}")),
    };
    Ok(notify(tx, &[to], &notice).await?)
}

async fn tell_again(db: &Db, number: i64) -> Result<()> {
    let mut tx = db.begin();
    lock(&mut tx, number).await?;
    let told = sqlx::query(TELL_AGAIN).bind(number);
    told.execute(tx.conn().await?).await?;
    Ok(tx.commit().await?)
}

async fn tell_held(db: &Db) -> Result<()> {
    let mut tx = db.begin();
    let conn = tx.conn().await?;
    let now = unix_now();
    let told: Vec<HeldFor> = sqlx::query_as(TELL_HELD)
        .bind(LEFT_PER_APP)
        .bind(now)
        .bind(A_DAY)
        .fetch_all(&mut *conn)
        .await?;
    for held in told {
        held.told_again(conn, now).await?;
    }
    Ok(tx.commit().await?)
}

async fn tell_apps_again(db: &Db) -> Option<Error> {
    let mut failure = tell_held(db).await.err();
    let unanswered: Result<Vec<i64>> = async {
        let mut tx = db.begin();
        let asked = sqlx::query_scalar(UNANSWERED);
        Ok(asked.fetch_all(tx.conn().await?).await?)
    }
    .await;
    match unanswered {
        Ok(numbers) => {
            for number in numbers {
                if let Err(error) = tell_again(db, number).await {
                    tracing::error!(number, %error, "an app does not hear a decision again");
                    failure = Some(error);
                }
            }
        }
        Err(error) => failure = Some(error),
    }
    failure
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
    let (mut cleared, mut after) = (0, 0);
    let mut failure = tell_apps_again(db).await;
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

async fn lock(tx: &mut Tx, number: i64) -> Result<()> {
    let conn = tx.conn().await?;
    lock_answers(conn, number).await?;
    sqlx::query(LOCK).bind(number).execute(conn).await?;
    Ok(())
}

async fn lock_due(tx: &mut Tx, number: i64) -> Result<bool> {
    lock(tx, number).await?;
    Ok(!due(tx, 0, Some(number)).await?.is_empty())
}
