use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Result};
use sqlx::PgConnection;

use crate::seen::require_reachable;
use crate::sql::query;
use crate::{Permissions, Person};

mod ending;
mod link;
mod policy;
mod rows;
mod told;
mod write;

pub(crate) use ending::leave;
pub use ending::{sweep, sweep_all};
pub use link::{link, link_stamp, unlock_link};
pub use policy::{LinkPolicy, link_policy};
use rows::{by_ids, shares};
pub use told::{Told, name_of, told};
pub use write::{change, share, unshare};

query!(OF_NODES, "shares/of_nodes.sql");
query!(GIVEN, "shares/given.sql");
query!(RECEIVED, "shares/received.sql");

pub const SHARE_LINK: &str = "files.share.link";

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
    Received,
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
    let me = ctx.require_person()?;
    let rows = match of {
        Of::Ids(ids) => return by_ids(c, me, ids).await,
        Of::Nodes(nodes) => {
            require_reachable(c, me, nodes).await?;
            let query = sqlx::query_as(OF_NODES.as_str()).bind(me).bind(nodes);
            query.fetch_all(c).await?
        }
        Of::Given => {
            let query = sqlx::query_as(GIVEN.as_str()).bind(me);
            query.fetch_all(c).await?
        }
        Of::Received => {
            let query = sqlx::query_as(RECEIVED.as_str()).bind(me).bind(unix_now());
            query.fetch_all(c).await?
        }
    };
    shares(rows)
}
