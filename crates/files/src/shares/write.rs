use std::collections::BTreeMap;

use acloud_base::notices::{Notice, notify};
use acloud_base::passwords::{hash_password, minimum_length, unread_rule};
use acloud_base::secret::{random_token, unix_now};
use acloud_base::{Ctx, Error, Result, Tx};
use sqlx::PgConnection;

use super::ending::{Receiver, end_reshares};
use super::policy::require_link;
use super::rows::by_ids;
use super::{Change, Changes, Grantee, Share, SharedWith, Terms};
use crate::held::{Held, load, owners};
use crate::history::record;
use crate::{Node, Permissions};

const TOKEN_LENGTH: usize = 15;
const INSERT: &str = include_str!("../../sql/shares/insert.sql");
const CHANGE: &str = include_str!("../../sql/shares/change.sql");
const IS_MISSING: &str = include_str!("../../sql/shares/missing_grantee.sql");
const DELETE: &str = "DELETE FROM shares WHERE id = ANY($1)";
const DROP_EXPIRED: &str =
    "DELETE FROM shares WHERE node_id = ANY($1) AND expires_at IS NOT NULL AND expires_at <= $2";
const OWNERS: &str = "SELECT DISTINCT held_with(n.owner_id)
    FROM shares s JOIN nodes n ON n.id = s.node_id WHERE s.id = ANY($1)";

#[derive(Default)]
struct New {
    nodes: Vec<i64>,
    people: Vec<Option<i64>>,
    groups: Vec<Option<i64>>,
    tokens: Vec<Option<String>>,
}

impl New {
    fn each(nodes: &[i64], with: &[Grantee]) -> Self {
        let mut all = Self::default();
        for node in nodes {
            for one in with {
                let (person, group, token) = match one {
                    Grantee::Person(id) => (Some(*id), None, None),
                    Grantee::Group(id) => (None, Some(*id), None),
                    Grantee::Link => (None, None, Some(random_token(TOKEN_LENGTH))),
                };
                all.nodes.push(*node);
                all.people.push(person);
                all.groups.push(group);
                all.tokens.push(token);
            }
        }
        all
    }

    async fn require_known(&self, c: &mut PgConnection) -> Result<()> {
        let is_missing: bool = sqlx::query_scalar(IS_MISSING)
            .bind(&self.people)
            .bind(&self.groups)
            .fetch_one(c)
            .await?;
        if is_missing {
            Err(Error::NotFound)
        } else {
            Ok(())
        }
    }
}

pub async fn share(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    nodes: &[i64],
    with: &[Grantee],
    terms: &Terms<'_>,
) -> Result<Vec<Share>> {
    let me = ctx.require_person()?;
    require_sound(Some(terms.permissions), terms.expires_at)?;
    let has_link = with.contains(&Grantee::Link);
    require_link_for(terms.password, has_link)?;
    let password = hashed(tx, terms.password).await?;
    let owners = owners(tx, nodes).await?;
    let c = tx.conn().await?;
    let link_ends_at = if has_link {
        require_link(c, ctx, password.is_some()).await?
    } else {
        None
    };
    let mut shared = Vec::with_capacity(nodes.len());
    for id in nodes {
        let [held] = load(c, ctx, &owners, [*id]).await?;
        require_shareable(&held, me, with, terms.permissions)?;
        shared.push(held.node);
    }
    let new = New::each(nodes, with);
    new.require_known(c).await?;
    sqlx::query(DROP_EXPIRED)
        .bind(nodes)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    let ids: Vec<i64> = sqlx::query_scalar(INSERT)
        .bind(&new.nodes)
        .bind(me)
        .bind(&new.people)
        .bind(&new.groups)
        .bind(&new.tokens)
        .bind(password)
        .bind(terms.permissions.bits())
        .bind(terms.expires_at)
        .bind(link_ends_at)
        .bind(unix_now())
        .fetch_all(&mut *c)
        .await
        .map_err(|error| Error::from(error).or_exists("share"))?;
    let shares = by_ids(c, me, &ids).await?;
    record_all(c, me, "shared", &shares).await?;
    announce(tx, &shared, &shares).await?;
    Ok(shares)
}

pub async fn change(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    ids: &[i64],
    changes: &Changes<'_>,
) -> Result<Vec<Share>> {
    let me = ctx.require_person()?;
    let (has_expiry, expires_at) = changes.expires_at.parts();
    let (has_password, password) = changes.password.parts();
    require_sound(changes.permissions, expires_at)?;
    let hash = hashed(tx, password).await?;
    let owners = tx.hold_found(OWNERS, ids).await?;
    let c = tx.conn().await?;
    let current = all_mine(c, me, ids).await?;
    let mut link_ends_at = None;
    for share in &current {
        require_link_for(password, matches!(share.with, SharedWith::Link { .. }))?;
        if let SharedWith::Link {
            has_password: had, ..
        } = share.with
        {
            let keeps_one = if has_password { hash.is_some() } else { had };
            link_ends_at = require_link(c, ctx, keeps_one).await?;
        }
        let [held] = load(c, ctx, &owners, [share.node_id]).await?;
        held.require_giving(changes.permissions.unwrap_or(share.permissions))?;
    }
    sqlx::query(CHANGE)
        .bind(ids)
        .bind(changes.permissions.map(Permissions::bits))
        .bind(has_expiry)
        .bind(expires_at)
        .bind(has_password)
        .bind(hash)
        .bind(link_ends_at)
        .execute(&mut *c)
        .await?;
    end_reshares(c, current.iter().map(receiver).collect()).await?;
    by_ids(c, me, ids).await
}

pub async fn unshare(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()> {
    let me = ctx.require_person()?;
    tx.hold_found(OWNERS, ids).await?;
    let c = tx.conn().await?;
    let current = all_mine(c, me, ids).await?;
    sqlx::query(DELETE).bind(ids).execute(&mut *c).await?;
    end_reshares(c, current.iter().map(receiver).collect()).await?;
    record_all(c, me, "unshared", &current).await
}

impl<T: Copy> Change<T> {
    const fn parts(self) -> (bool, Option<T>) {
        match self {
            Self::Keep => (false, None),
            Self::Clear => (true, None),
            Self::Set(value) => (true, Some(value)),
        }
    }
}

fn require_sound(permissions: Option<Permissions>, expires_at: Option<i64>) -> Result<()> {
    if permissions.is_some_and(|given| !given.allows(Permissions::READ)) {
        return Err(Error::invalid("permissions", "a share must allow reading"));
    }
    if expires_at.is_some_and(|at| at <= unix_now()) {
        return Err(Error::invalid(
            "expires_at",
            "the expiry must be in the future",
        ));
    }
    Ok(())
}

fn require_link_for(password: Option<&str>, is_link: bool) -> Result<()> {
    if password.is_some() && !is_link {
        return Err(Error::invalid(
            "password",
            "only link shares have a password",
        ));
    }
    Ok(())
}

fn require_shareable(
    held: &Held,
    me: i64,
    with: &[Grantee],
    permissions: Permissions,
) -> Result<()> {
    held.require(Permissions::SHARE)?;
    held.require(Permissions::READ)?;
    if held.node.parent_id.is_none() || !held.is_reachable {
        return Err(Error::invalid("node", "this node cannot be shared"));
    }
    held.require_giving(permissions)?;
    let has_it = |id: i64| with.contains(&Grantee::Person(id));
    if has_it(me) || has_it(held.node.owner_id) {
        return Err(Error::invalid(
            "grantee",
            "a file cannot be shared with its owner",
        ));
    }
    Ok(())
}

async fn hashed(tx: &mut Tx, password: Option<&str>) -> Result<Option<String>> {
    match password {
        Some(password) => {
            let minimum = minimum_length(tx.conn().await?)
                .await
                .map_err(unread_rule)?;
            Ok(Some(hash_password(minimum, password.to_owned()).await?))
        }
        None => Ok(None),
    }
}

async fn all_mine(c: &mut PgConnection, me: i64, ids: &[i64]) -> Result<Vec<Share>> {
    let found = by_ids(c, me, ids).await?;
    if ids.iter().all(|id| found.iter().any(|one| one.id == *id)) {
        Ok(found)
    } else {
        Err(Error::NotFound)
    }
}

const fn receiver(share: &Share) -> Receiver {
    let (user_id, group_id) = match &share.with {
        SharedWith::Person { person, .. } => (Some(person.id), None),
        SharedWith::Group { id, .. } => (None, Some(*id)),
        SharedWith::Link { .. } => (None, None),
    };
    Receiver { user_id, group_id }
}

async fn record_all(c: &mut PgConnection, me: i64, kind: &str, shares: &[Share]) -> Result<()> {
    for share in shares {
        let name = match &share.with {
            SharedWith::Person { person, .. } => &person.name,
            SharedWith::Group { name, .. } => name,
            SharedWith::Link { .. } => "link",
        };
        record(c, share.node_id, me, kind, Some(name)).await?;
    }
    Ok(())
}

async fn announce(tx: &mut Tx, nodes: &[Node], shares: &[Share]) -> Result<()> {
    for node in nodes {
        let given = shares.iter().filter(|share| share.node_id == node.id);
        let people: Vec<i64> = given.filter_map(|share| receiver(share).user_id).collect();
        let Some(sharer) = shares.first().filter(|_| !people.is_empty()) else {
            continue;
        };
        let by = &sharer.sharer.name;
        let href = if node.is_dir {
            format!("/files/folders/{}", node.id)
        } else {
            "/files/shared".to_owned()
        };
        let notice = Notice {
            app: "files",
            kind: "shared",
            title: &format!("{by} shared {} with you", node.name),
            details: BTreeMap::from([
                ("name".to_owned(), node.name.clone()),
                ("by".to_owned(), by.clone()),
            ]),
            href: Some(&href),
        };
        notify(tx, &people, &notice).await?;
    }
    Ok(())
}
