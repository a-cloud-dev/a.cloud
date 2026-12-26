use acloud_base::{Error, Result};
use sqlx::PgConnection;

use super::{Share, SharedWith};
use crate::sql::query;
use crate::{Permissions, Person};

query!(BY_IDS, "shares/by_ids.sql");

#[derive(sqlx::FromRow)]
pub(super) struct ShareRow {
    id: i64,
    node_id: i64,
    sharer_id: i64,
    permissions: i32,
    expires_at: Option<i64>,
    created_at: i64,
    token: Option<String>,
    has_password: bool,
    sharer_username: String,
    sharer_name: String,
    person_id: Option<i64>,
    person_username: Option<String>,
    person_name: Option<String>,
    person_email: Option<String>,
    group_id: Option<i64>,
    group_name: Option<String>,
    group_members: i64,
}

impl TryFrom<ShareRow> for Share {
    type Error = Error;

    fn try_from(row: ShareRow) -> Result<Self> {
        let with = if let Some(token) = row.token {
            SharedWith::Link {
                token,
                has_password: row.has_password,
            }
        } else if let Some((id, name)) = row.group_id.zip(row.group_name) {
            SharedWith::Group {
                id,
                name,
                members: row.group_members,
            }
        } else {
            let person = row.person_id.zip(row.person_username).zip(row.person_name);
            let ((id, username), name) = person.ok_or(Error::NotFound)?;
            SharedWith::Person {
                person: Person { id, username, name },
                email: row.person_email,
            }
        };
        Ok(Self {
            id: row.id,
            node_id: row.node_id,
            sharer: Person {
                id: row.sharer_id,
                username: row.sharer_username,
                name: row.sharer_name,
            },
            with,
            permissions: Permissions::from_bits(row.permissions),
            expires_at: row.expires_at,
            created_at: row.created_at,
        })
    }
}

pub(super) fn shares(rows: Vec<ShareRow>) -> Result<Vec<Share>> {
    rows.into_iter().map(Share::try_from).collect()
}

pub(super) async fn by_ids(c: &mut PgConnection, me: i64, ids: &[i64]) -> Result<Vec<Share>> {
    shares(
        sqlx::query_as(BY_IDS.as_str())
            .bind(me)
            .bind(ids)
            .fetch_all(c)
            .await?,
    )
}
