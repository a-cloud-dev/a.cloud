use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Actor, Ctx, Error, Keys, Result, Tx};
use sqlx::PgConnection;

use crate::Permissions;
use crate::held::hold;

const CHECK: &str = include_str!("../sql/locks/check.sql");
const COVERING: &str = include_str!("../sql/locks/covering.sql");
const APPLYING: &str = include_str!("../sql/locks/applying.sql");
const ROOM: &str = include_str!("../sql/locks/room.sql");
const INSERT: &str = include_str!("../sql/locks/insert.sql");
const REFRESH: &str = include_str!("../sql/locks/refresh.sql");
const HOLDERS: &str = include_str!("../sql/locks/holders.sql");
const ONE_AT_A_TIME: (i32, i32) = (0x6c6f_636b, 1);
const MAX_LOCKS_PER_PERSON: i64 = 1000;
const MAX_OWNER_INFO_BYTES: usize = 4096;
const MAX_FOREIGN_TIMEOUT: i64 = 3_600;
pub const MAX_TIMEOUT: i64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Lock {
    pub node_id: i64,
    pub owner_id: i64,
    pub token: String,
    pub is_exclusive: bool,
    pub is_infinite: bool,
    pub owner_info: String,
    pub timeout: i64,
    pub expires_at: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct NewLock<'a> {
    pub node_id: i64,
    pub is_exclusive: bool,
    pub is_infinite: bool,
    pub owner_info: &'a str,
    pub timeout: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Node(i64),
    Tree(i64),
    NewIn(i64),
}

impl Spot {
    const fn node(self) -> i64 {
        match self {
            Self::Node(id) | Self::Tree(id) | Self::NewIn(id) => id,
        }
    }

    const fn is_own(self) -> bool {
        !matches!(self, Self::NewIn(_))
    }
}

#[derive(sqlx::FromRow)]
struct InTheWay {
    idx: i64,
    token: String,
    owner_id: i64,
    node_owner: i64,
}

#[derive(sqlx::FromRow)]
struct Room {
    is_file_owner: bool,
    held: i64,
    is_taken: bool,
}

#[derive(sqlx::FromRow)]
struct Holding {
    id: i64,
    token: String,
    is_holder: bool,
    is_privileged: bool,
}

pub async fn list(c: &mut PgConnection, nodes: &[i64]) -> Result<Vec<Lock>> {
    Ok(sqlx::query_as(COVERING)
        .bind(nodes)
        .bind(unix_now())
        .fetch_all(c)
        .await?)
}

pub async fn applying(c: &mut PgConnection, asked: &[(Spot, String)]) -> Result<Vec<bool>> {
    let nodes: Vec<i64> = asked.iter().map(|(spot, _)| spot.node()).collect();
    let own: Vec<bool> = asked.iter().map(|(spot, _)| spot.is_own()).collect();
    let tokens: Vec<&str> = asked.iter().map(|(_, token)| token.as_str()).collect();
    Ok(sqlx::query_scalar(APPLYING)
        .bind(unix_now())
        .bind(nodes)
        .bind(own)
        .bind(tokens)
        .fetch_all(c)
        .await?)
}

pub async fn require_free(c: &mut PgConnection, ctx: &Ctx<'_>, spots: &[Spot]) -> Result<()> {
    let nodes: Vec<i64> = spots.iter().map(|spot| spot.node()).collect();
    let trees: Vec<bool> = spots
        .iter()
        .map(|spot| matches!(spot, Spot::Tree(_)))
        .collect();
    let own: Vec<bool> = spots.iter().map(|spot| spot.is_own()).collect();
    let found: Vec<InTheWay> = sqlx::query_as(CHECK)
        .bind(nodes)
        .bind(unix_now())
        .bind(trees)
        .bind(own)
        .fetch_all(c)
        .await?;
    let is_blocked = found.iter().any(|lock| {
        !found
            .iter()
            .any(|other| other.idx == lock.idx && may_pass(ctx.actor, ctx.keys, other))
    });
    if is_blocked {
        return Err(Error::Locked);
    }
    Ok(())
}

pub async fn lock(tx: &mut Tx, ctx: &Ctx<'_>, new: &NewLock<'_>) -> Result<Lock> {
    if new.owner_info.len() > MAX_OWNER_INFO_BYTES {
        return Err(Error::invalid("lock", "the owner information is too long"));
    }
    let person = ctx.require_person()?;
    let now = unix_now();
    hold(tx, ctx, new.node_id)
        .await?
        .require(Permissions::UPDATE)?;
    let c = tx.conn().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(ONE_AT_A_TIME.0)
        .bind(ONE_AT_A_TIME.1)
        .execute(&mut *c)
        .await?;
    let room: Room = sqlx::query_as(ROOM)
        .bind(person)
        .bind(new.node_id)
        .bind(now)
        .bind(new.is_exclusive)
        .bind(new.is_infinite)
        .fetch_one(&mut *c)
        .await?;
    if room.held >= MAX_LOCKS_PER_PERSON {
        return Err(Error::QuotaExceeded);
    }
    if room.is_taken {
        return Err(Error::Locked);
    }
    let longest = if room.is_file_owner {
        MAX_TIMEOUT
    } else {
        MAX_FOREIGN_TIMEOUT
    };
    Ok(sqlx::query_as(INSERT)
        .bind(new.node_id)
        .bind(person)
        .bind(new_token())
        .bind(new.is_exclusive)
        .bind(new.is_infinite)
        .bind(new.owner_info)
        .bind(new.timeout.clamp(1, longest))
        .bind(now)
        .fetch_one(c)
        .await?)
}

pub async fn refresh(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, timeout: i64) -> Result<Option<Lock>> {
    let Keys::Tokens(tokens) = ctx.keys else {
        return Ok(None);
    };
    hold(tx, ctx, node).await?.require(Permissions::UPDATE)?;
    Ok(sqlx::query_as(REFRESH)
        .bind(tokens)
        .bind(unix_now())
        .bind(node)
        .bind(timeout)
        .bind(ctx.require_person()?)
        .bind(MAX_TIMEOUT)
        .bind(MAX_FOREIGN_TIMEOUT)
        .fetch_optional(tx.conn().await?)
        .await?)
}

pub async fn unlock(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, token: Option<&str>) -> Result<bool> {
    let c = tx.conn().await?;
    let holdings: Vec<Holding> = sqlx::query_as(HOLDERS)
        .bind(ctx.require_person()?)
        .bind(unix_now())
        .bind(node)
        .fetch_all(&mut *c)
        .await?;
    let named = |held: &&Holding| token.is_none_or(|token| held.token == token);
    let may_release = |held: &&Holding| held.is_privileged || (token.is_some() && held.is_holder);
    let doomed: Vec<i64> = holdings
        .iter()
        .filter(named)
        .filter(may_release)
        .map(|held| held.id)
        .collect();
    if doomed.is_empty() {
        let is_there = token.is_some() && holdings.iter().any(|held| named(&held));
        return if is_there {
            Err(Error::Forbidden)
        } else {
            Ok(false)
        };
    }
    sqlx::query("DELETE FROM node_locks WHERE id = ANY($1)")
        .bind(doomed)
        .execute(c)
        .await?;
    Ok(true)
}

pub async fn sweep(tx: &mut Tx) -> Result<u64> {
    let removed = sqlx::query("DELETE FROM node_locks WHERE expires_at <= $1")
        .bind(unix_now())
        .execute(tx.conn().await?)
        .await?;
    Ok(removed.rows_affected())
}

fn may_pass(actor: Actor, keys: Keys<'_>, lock: &InTheWay) -> bool {
    let is_mine = actor.account() == Some(lock.owner_id);
    let is_on_my_file = actor.account() == Some(lock.node_owner);
    match keys {
        Keys::OfPerson => is_mine || is_on_my_file,
        Keys::Tokens(held) => (is_on_my_file && !is_mine) || held.contains(&lock.token),
    }
}

fn new_token() -> String {
    let hex = random_token(32).to_lowercase();
    let part = |from: usize, to: usize| hex[from..to].to_owned();
    format!(
        "opaquelocktoken:{}-{}-4{}-a{}-{}",
        part(0, 8),
        part(8, 12),
        part(12, 15),
        part(15, 18),
        part(18, 30)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: Actor = Actor::Person(1);

    fn of(owner_id: i64, node_owner: i64) -> InTheWay {
        InTheWay {
            idx: 1,
            token: "t".to_owned(),
            owner_id,
            node_owner,
        }
    }

    #[test]
    fn tokens_look_like_uuids() {
        let token = new_token();
        assert!(token.starts_with("opaquelocktoken:"));
        assert_eq!(token.len(), "opaquelocktoken:".len() + 36);
        assert_ne!(token, new_token());
    }

    #[test]
    fn a_person_passes_their_own_locks_and_all_on_their_files() {
        assert!(may_pass(ME, Keys::OfPerson, &of(1, 9)));
        assert!(may_pass(ME, Keys::OfPerson, &of(2, 1)));
        assert!(!may_pass(ME, Keys::OfPerson, &of(2, 9)));
    }

    #[test]
    fn a_token_passes_its_lock_and_an_owner_passes_those_of_others_only() {
        let none = Keys::Tokens(&[]);
        assert!(may_pass(ME, Keys::Tokens(&["t".to_owned()]), &of(2, 9)));
        assert!(!may_pass(ME, none, &of(2, 9)));
        assert!(may_pass(ME, none, &of(2, 1)));
        assert!(!may_pass(ME, none, &of(1, 1)));
    }

    #[test]
    fn a_link_passes_nothing() {
        assert!(!may_pass(Actor::Link(1), Keys::OfPerson, &of(1, 1)));
    }
}
