use acloud_base::{Ctx, Db, Gate, Result, Tx};
use sqlx::PgConnection;

use crate::{Permissions, Person, unmoved};

mod leave;

pub(crate) use leave::leave;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub id: i64,
    pub node_id: i64,
    pub sharer: Person,
    pub with: SharedWith,
    pub permissions: Permissions,
    pub expires_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedWith {
    Person {
        person: Person,
        email: Option<String>,
    },
    Group {
        id: i64,
        name: String,
        members: i64,
    },
    Link {
        token: String,
        has_password: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Of<'a> {
    Ids(&'a [i64]),
    Nodes(&'a [i64]),
    Given,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grantee {
    Person(i64),
    Group(i64),
    Link,
}

#[derive(Clone, Copy, Debug)]
pub struct Terms<'a> {
    pub permissions: Permissions,
    pub expires_at: Option<i64>,
    pub password: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct Changes<'a> {
    pub permissions: Option<Permissions>,
    pub expires_at: Change<i64>,
    pub password: Change<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub enum Change<T> {
    Keep,
    Clear,
    Set(T),
}

pub async fn list(c: &mut PgConnection, ctx: &Ctx<'_>, of: Of<'_>) -> Result<Vec<Share>> {
    unmoved((c, ctx, of))
}

pub async fn share(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    nodes: &[i64],
    with: &[Grantee],
    terms: &Terms<'_>,
) -> Result<Vec<Share>> {
    unmoved((tx, ctx, nodes, with, terms))
}

pub async fn change(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    ids: &[i64],
    changes: &Changes<'_>,
) -> Result<Vec<Share>> {
    unmoved((tx, ctx, ids, changes))
}

pub async fn unshare(tx: &mut Tx, ctx: &Ctx<'_>, ids: &[i64]) -> Result<()> {
    unmoved((tx, ctx, ids))
}

pub async fn link(c: &mut PgConnection, gate: &dyn Gate, token: &str) -> Result<Share> {
    unmoved((c, gate, token))
}

pub async fn unlock_link(
    db: &Db,
    gate: &dyn Gate,
    token: &str,
    password: &str,
    client: &str,
) -> Result<Share> {
    unmoved((db, gate, token, password, client))
}

pub async fn sweep(tx: &mut Tx) -> Result<u64> {
    unmoved(tx)
}
