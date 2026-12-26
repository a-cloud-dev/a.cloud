use acloud_base::settings;
use sqlx::PgConnection;

use super::prune::{members_of, prune_resharers};
use super::rows::{self, ShareRow};
use super::{
    Grantee, LINK_EXPIRY, LINK_PASSWORD, LINKS_ON, link_expiry_days, link_needs_password,
    links_are_enabled,
};
use super::{NewGrantee, PasswordChange, Share, ShareTerms, Shares, validate_terms};
use crate::files::Permissions;
use crate::files::txn::Held;
use crate::secret::{random_token, unix_now};
use crate::{Error, Result};
use acloud_people::passwords::hash_password;

const TOKEN_LENGTH: usize = 15;

const INSERT: &str = include_str!("../../sql/shares/insert.sql");

const UPDATE: &str = include_str!("../../sql/shares/update.sql");

const DELETE: &str = include_str!("../../sql/shares/delete.sql");

const SHARE_NODE: &str = include_str!("../../sql/shares/share_node.sql");

const GRANTEE_EXISTS: &str = include_str!("../../sql/shares/grantee_exists.sql");

async fn hashed(grantee_is_link: bool, change: &PasswordChange) -> Result<(bool, Option<String>)> {
    match change {
        PasswordChange::Keep => Ok((false, None)),
        PasswordChange::Clear => Ok((true, None)),
        PasswordChange::Set(_) if !grantee_is_link => Err(Error::invalid(
            "password",
            "only link shares have a password",
        )),
        PasswordChange::Set(password) => Ok((true, Some(hash_password(password.clone()).await?))),
    }
}

fn require_ceiling(held: &Held, wanted: Permissions) -> Result<()> {
    let is_within = wanted.bits() & !(held.bits & held.granted) == 0;
    if is_within {
        Ok(())
    } else {
        Err(Error::Forbidden)
    }
}

async fn with_link_policy(
    conn: &mut PgConnection,
    mut terms: ShareTerms,
    has_password: bool,
) -> Result<ShareTerms> {
    let stored = settings(conn, &[LINKS_ON, LINK_EXPIRY, LINK_PASSWORD]).await?;
    let value = |key: &str| stored.get(key).map(String::as_str);
    if !links_are_enabled(value(LINKS_ON)) {
        return Err(Error::Forbidden);
    }
    let days = link_expiry_days(value(LINK_EXPIRY));
    if days > 0 && terms.expires_at.is_none() {
        terms.expires_at = Some(unix_now() + days * 86_400);
    }
    let will_have_password = match &terms.password {
        PasswordChange::Keep => has_password,
        PasswordChange::Clear => false,
        PasswordChange::Set(text) => !text.is_empty(),
    };
    if link_needs_password(value(LINK_PASSWORD)) && !will_have_password {
        return Err(Error::invalid(
            "password",
            "links need a password on this server",
        ));
    }
    Ok(terms)
}

async fn check_grantee(
    conn: &mut PgConnection,
    grantee: NewGrantee,
    user_id: i64,
    owner_id: i64,
) -> Result<()> {
    let (is_user, id) = match grantee {
        NewGrantee::Link => return Ok(()),
        NewGrantee::User(id) => (true, id),
        NewGrantee::Group(id) => (false, id),
    };
    if is_user && (id == user_id || id == owner_id) {
        return Err(Error::invalid(
            "grantee",
            "a file cannot be shared with its owner",
        ));
    }
    let exists: bool = sqlx::query_scalar(GRANTEE_EXISTS)
        .bind(is_user)
        .bind(id)
        .fetch_one(conn)
        .await?;
    if exists { Ok(()) } else { Err(Error::NotFound) }
}

impl Shares {
    pub async fn create(
        &self,
        user_id: i64,
        node_id: i64,
        grantee: NewGrantee,
        terms: ShareTerms,
    ) -> Result<Share> {
        let terms = if grantee == NewGrantee::Link {
            with_link_policy(&mut *self.db.acquire().await?, terms, false).await?
        } else {
            terms
        };
        validate_terms(&terms)?;
        let (_, password) = hashed(grantee == NewGrantee::Link, &terms.password).await?;
        if grantee == NewGrantee::Link {
            self.require_giving_links(user_id).await?;
        }
        let mut locked = self.files.begin_locked(user_id, &[node_id]).await?;
        let held = locked.get(node_id)?.clone();
        held.require(Permissions::SHARE)?;
        held.require(Permissions::READ)?;
        if held.node.parent_id.is_none() || !held.is_reachable {
            return Err(Error::invalid("node", "this node cannot be shared"));
        }
        require_ceiling(&held, terms.permissions)?;
        check_grantee(&mut locked.tx, grantee, user_id, held.node.owner_id).await?;
        sqlx::query(
            "DELETE FROM shares WHERE node_id = $1 AND expires_at IS NOT NULL AND expires_at <= $2",
        )
        .bind(node_id)
        .bind(unix_now())
        .execute(&mut *locked.tx)
        .await?;
        let id = insert(&mut locked.tx, user_id, node_id, grantee, &terms, password).await?;
        let share = fetch(&mut locked.tx, id).await?;
        let label = grantee_label(&mut locked.tx, grantee).await?;
        crate::files::record_in(&mut locked.tx, node_id, user_id, "shared", Some(&label)).await?;
        locked.tx.commit().await?;
        Ok(share)
    }

    async fn require_giving_links(&self, user_id: i64) -> Result<()> {
        let action = crate::iam::catalogue::SHARE_LINK;
        self.iam
            .require(user_id, action, crate::iam::Resource::SYSTEM)
            .await
    }

    pub async fn update(&self, user_id: i64, share_id: i64, terms: ShareTerms) -> Result<Share> {
        validate_terms(&terms)?;
        let found = self.find(user_id, share_id).await?;
        if matches!(found.grantee, Grantee::Link { .. }) {
            self.require_giving_links(user_id).await?;
        }
        let node_id = found.node_id;
        let mut locked = self.files.begin_locked(user_id, &[node_id]).await?;
        let held = locked.get(node_id)?.clone();
        let current: ShareRow = sqlx::query_as(rows::FIND.as_str())
            .bind(user_id)
            .bind(share_id)
            .fetch_one(&mut *locked.tx)
            .await?;
        let current = current.into_share()?;
        held.require(Permissions::READ)?;
        require_ceiling(&held, terms.permissions)?;
        let (is_link, terms) = match current.grantee {
            Grantee::Link { has_password, .. } => {
                let terms = with_link_policy(&mut locked.tx, terms, has_password).await?;
                (true, terms)
            }
            Grantee::User(_) | Grantee::Group(_) => (false, terms),
        };
        let (is_changed, password) = hashed(is_link, &terms.password).await?;
        sqlx::query(UPDATE)
            .bind(share_id)
            .bind(terms.permissions.bits())
            .bind(terms.expires_at)
            .bind(is_changed)
            .bind(password)
            .execute(&mut *locked.tx)
            .await?;
        prune_after(&mut locked.tx, &current).await?;
        let share = fetch(&mut locked.tx, share_id).await?;
        locked.tx.commit().await?;
        Ok(share)
    }

    pub async fn delete(&self, user_id: i64, share_id: i64) -> Result<()> {
        let node_id: i64 = sqlx::query_scalar(SHARE_NODE)
            .bind(share_id)
            .fetch_one(&self.db)
            .await?;
        let mut locked = self.files.begin_locked(user_id, &[node_id]).await?;
        locked.get(node_id)?;
        let current: ShareRow = sqlx::query_as(rows::FIND.as_str())
            .bind(user_id)
            .bind(share_id)
            .fetch_one(&mut *locked.tx)
            .await?;
        let current = current.into_share()?;
        sqlx::query(DELETE)
            .bind(share_id)
            .fetch_all(&mut *locked.tx)
            .await?;
        prune_after(&mut locked.tx, &current).await?;
        let label = match &current.grantee {
            Grantee::User(user) => user.display_name.clone(),
            Grantee::Group(group) => group.name.clone(),
            Grantee::Link { .. } => "link".to_owned(),
        };
        crate::files::record_in(&mut locked.tx, node_id, user_id, "unshared", Some(&label)).await?;
        locked.tx.commit().await?;
        Ok(())
    }
}

async fn grantee_label(conn: &mut PgConnection, grantee: NewGrantee) -> Result<String> {
    Ok(match grantee {
        NewGrantee::Link => "link".to_owned(),
        NewGrantee::User(id) => {
            sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1")
                .bind(id)
                .fetch_one(conn)
                .await?
        }
        NewGrantee::Group(id) => {
            sqlx::query_scalar("SELECT name FROM groups WHERE id = $1")
                .bind(id)
                .fetch_one(conn)
                .await?
        }
    })
}

async fn prune_after(conn: &mut PgConnection, share: &Share) -> Result<()> {
    let affected = match &share.grantee {
        Grantee::User(user) => vec![user.id],
        Grantee::Group(group) => members_of(conn, &[group.id]).await?,
        Grantee::Link { .. } => Vec::new(),
    };
    prune_resharers(conn, affected).await
}

async fn fetch(conn: &mut PgConnection, share_id: i64) -> Result<Share> {
    let row: ShareRow = sqlx::query_as(rows::BY_ID.as_str())
        .bind(share_id)
        .fetch_one(conn)
        .await?;
    row.into_share()
}

async fn insert(
    conn: &mut PgConnection,
    user_id: i64,
    node_id: i64,
    grantee: NewGrantee,
    terms: &ShareTerms,
    password: Option<String>,
) -> Result<i64> {
    let (user, group, is_link) = match grantee {
        NewGrantee::User(id) => (Some(id), None, false),
        NewGrantee::Group(id) => (None, Some(id), false),
        NewGrantee::Link => (None, None, true),
    };
    let token = is_link.then(|| random_token(TOKEN_LENGTH));
    sqlx::query_scalar(INSERT)
        .bind(node_id)
        .bind(user_id)
        .bind(user)
        .bind(group)
        .bind(&token)
        .bind(&password)
        .bind(terms.permissions.bits())
        .bind(terms.expires_at)
        .bind(unix_now())
        .fetch_one(conn)
        .await
        .map_err(|error| Error::from(error).or_exists("share"))
}
