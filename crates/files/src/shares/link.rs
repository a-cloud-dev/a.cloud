use acloud_base::passwords::verify_hash;
use acloud_base::refusals::Refusal;
use acloud_base::secret::unix_now;
use acloud_base::{
    Actor, Attempts, Db, Error, Gate, Result, Verdict, address_key, only, wider_network_key,
};
use sqlx::PgConnection;

use super::rows::ShareRow;
use super::{SHARE_LINK, Share};
use crate::Permissions;
use crate::sql::query;

query!(LINK, "shares/link.sql");

const GUESSES: Attempts = Attempts::new(10, 60);
const GUESSES_OF_ONE_NETWORK: Attempts = Attempts::new(50, 3_600);
const GUESSES_ON_A_LINK: Attempts = Attempts::new(1_000, 3_600);
const GUESSES_ON_A_SPENT_LINK: i32 = 3;
const WIDER_GUESSES_ON_A_SPENT_LINK: Attempts = Attempts::new(3, 3_600);
const MAX_TOKEN_CHARS: usize = 64;

#[derive(sqlx::FromRow)]
struct LinkRow {
    #[sqlx(flatten)]
    share: ShareRow,
    password: Option<String>,
    held: i32,
}

pub async fn link(c: &mut PgConnection, gate: &dyn Gate, token: &str) -> Result<Share> {
    Ok(open(c, gate, token).await?.0)
}

pub async fn link_stamp(
    c: &mut PgConnection,
    gate: &dyn Gate,
    token: &str,
) -> Result<(Share, Option<String>)> {
    open(c, gate, token).await
}

pub async fn unlock_link(
    db: &Db,
    gate: &dyn Gate,
    token: &str,
    password: &str,
    client: &str,
) -> Result<Share> {
    let (share, hash) = open(&mut *db.connection().await?, gate, token).await?;
    let Some(hash) = hash else {
        return Ok(share);
    };
    let token: String = token.chars().take(MAX_TOKEN_CHARS).collect();
    let password_of_now = blake3::hash(hash.as_bytes()).to_hex();
    let on_the_link = format!("link|{token}|{password_of_now}|*");
    let network = address_key(client);
    let soon = format!("link|{token}|{password_of_now}|{network}");
    let this_hour = format!("link-hour|{token}|{password_of_now}|{network}");
    let wider = wider_network_key(client);
    let around = format!("link-wide|{token}|{password_of_now}|{wider}");
    GUESSES.count(db, &soon).await?;
    let of_this_network = GUESSES_OF_ONE_NETWORK.tally(db, &this_hour).await?;
    let is_spent = match GUESSES_ON_A_LINK.count(db, &on_the_link).await {
        Err(Error::Throttled) => true,
        counted => counted.map(|()| false)?,
    };
    if is_spent {
        if of_this_network > GUESSES_ON_A_SPENT_LINK {
            return Err(spent(gate, &share));
        }
        match WIDER_GUESSES_ON_A_SPENT_LINK.count(db, &around).await {
            Err(Error::Throttled) => return Err(spent(gate, &share)),
            counted => counted?,
        }
    }
    if !verify_hash(password.to_owned(), hash).await? {
        return Err(Error::Unauthorized);
    }
    Attempts::forget(db, &soon).await?;
    Attempts::forget(db, &this_hour).await?;
    Attempts::take_back(db, &on_the_link).await?;
    if is_spent {
        Attempts::take_back(db, &around).await?;
    }
    Ok(share)
}

fn spent(gate: &dyn Gate, share: &Share) -> Error {
    gate.refused(Refusal {
        actor: Actor::Link(share.id),
        action: "files.share.unlock".to_owned(),
        kind: "share",
        object: share.id,
        rule: None,
        reason: "too many wrong passwords for this link".to_owned(),
    });
    Error::Throttled
}

async fn open(
    c: &mut PgConnection,
    gate: &dyn Gate,
    token: &str,
) -> Result<(Share, Option<String>)> {
    let row: LinkRow = sqlx::query_as(LINK.as_str())
        .bind(token)
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    let share = Share::try_from(row.share)?;
    let sharer = Actor::Person(share.sharer.id);
    let left = only(gate.lenses(c, &[sharer]).await?)?.left_of(row.held);
    let may_read = Permissions::from_bits(left).allows(Permissions::READ);
    if !may_read {
        return Err(Error::NotFound);
    }
    match gate.allows(c, sharer, SHARE_LINK).await? {
        Verdict::Allowed => return Ok((share, row.password)),
        Verdict::Refused(Some(refusal)) => gate.refused(Refusal {
            actor: Actor::Link(share.id),
            ..refusal
        }),
        Verdict::Refused(None) => {}
    }
    Err(Error::NotFound)
}
