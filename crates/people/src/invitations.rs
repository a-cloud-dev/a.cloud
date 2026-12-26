use acloud_base::audit::{self, Outcome};
use acloud_base::secret::{digest, random_token, unix_now};
use acloud_base::{Error, Result, Tx};
use sqlx::PgConnection;

use crate::users::{NewUser, User, insert, validate_username};
use crate::{By, Homes, groups};

const TOKEN_LENGTH: usize = 40;
const MAX_VALID_DAYS: i64 = 30;
const SECONDS_PER_DAY: i64 = 86_400;

macro_rules! its_maker_still_administers {
    ($lock:literal) => {
        concat!(
            " AND EXISTS (SELECT FROM users m WHERE m.id = i.created_by
                AND m.is_admin AND NOT m.is_disabled AND m.deleted_at IS NULL",
            $lock,
            ")"
        )
    };
}

const TAKEN: &str = "SELECT EXISTS (SELECT FROM users
    WHERE email_confirmed AND lower(email) = lower($1) AND deleted_at IS NULL)";

const INSERT: &str = "INSERT INTO user_invitations
        (token_hash, email, display_name, group_ids, quota_bytes, created_by, created_at, expires_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
    RETURNING id, email, display_name, group_ids, quota_bytes, created_at, expires_at";

const PENDING: &str = concat!(
    "SELECT id, email, display_name, group_ids, quota_bytes, created_at, expires_at
    FROM user_invitations i WHERE used_at IS NULL AND revoked_at IS NULL AND expires_at > $1",
    its_maker_still_administers!(""),
    " ORDER BY created_at DESC, id DESC"
);

const OPEN: &str = concat!(
    "SELECT id, email, display_name, group_ids, quota_bytes, created_at, expires_at
    FROM user_invitations i
    WHERE token_hash = $1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at > $2",
    its_maker_still_administers!("")
);

const CLAIM: &str = concat!(
    "UPDATE user_invitations i SET used_at = $2
    WHERE token_hash = $1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at > $2",
    its_maker_still_administers!(" FOR SHARE"),
    " RETURNING id, email, display_name, group_ids, quota_bytes, created_at, expires_at"
);

const REVOKE: &str = "UPDATE user_invitations SET revoked_at = $2
    WHERE id = ANY($1) AND used_at IS NULL AND revoked_at IS NULL RETURNING id, email";

#[derive(Clone, Copy, Debug)]
pub struct NewInvitation<'a> {
    pub email: &'a str,
    pub display_name: &'a str,
    pub group_ids: &'a [i64],
    pub quota_bytes: Option<i64>,
    pub valid_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Invitation {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub group_ids: Vec<i64>,
    pub quota_bytes: Option<i64>,
    pub created_at: i64,
    pub expires_at: i64,
}

pub async fn invite(
    tx: &mut Tx,
    by: &By<'_>,
    new: NewInvitation<'_>,
) -> Result<(Invitation, String)> {
    by.administering_first(tx.conn().await?).await?;
    let maker = by.account().ok_or(Error::Forbidden)?;
    let email = new.email.trim();
    if email.is_empty() || !email.contains('@') || email.len() > 254 {
        return Err(Error::invalid("email", "enter an email address"));
    }
    if !(1..=MAX_VALID_DAYS).contains(&new.valid_days) {
        return Err(Error::invalid("validDays", "use 1 to 30 days"));
    }
    let taken: bool = sqlx::query_scalar(TAKEN)
        .bind(email)
        .fetch_one(tx.conn().await?)
        .await?;
    if taken {
        return Err(Error::AlreadyExists(email.to_owned()));
    }
    let token = random_token(TOKEN_LENGTH);
    let now = unix_now();
    let invitation: Invitation = sqlx::query_as(INSERT)
        .bind(digest(&token).as_slice())
        .bind(email)
        .bind(new.display_name.trim())
        .bind(new.group_ids)
        .bind(new.quota_bytes)
        .bind(maker)
        .bind(now)
        .bind(now + new.valid_days * SECONDS_PER_DAY)
        .fetch_one(tx.conn().await?)
        .await?;
    let made = by.event("admin.invitation.create", Outcome::Ok).about(
        "invitation",
        &invitation.id.to_string(),
        email,
    );
    audit::record(tx, &[made]).await?;
    Ok((invitation, token))
}

pub async fn pending(c: &mut PgConnection) -> Result<Vec<Invitation>> {
    Ok(sqlx::query_as(PENDING)
        .bind(unix_now())
        .fetch_all(c)
        .await?)
}

pub async fn revoke(tx: &mut Tx, by: &By<'_>, ids: &[i64]) -> Result<()> {
    by.administering_first(tx.conn().await?).await?;
    let revoked: Vec<(i64, String)> = sqlx::query_as(REVOKE)
        .bind(ids)
        .bind(unix_now())
        .fetch_all(tx.conn().await?)
        .await?;
    if revoked.len() < ids.len() {
        return Err(Error::NotFound);
    }
    let events: Vec<_> = revoked
        .into_iter()
        .map(|(id, email)| {
            by.event("admin.invitation.revoke", Outcome::Ok).about(
                "invitation",
                &id.to_string(),
                &email,
            )
        })
        .collect();
    audit::record(tx, &events).await
}

pub async fn open(c: &mut PgConnection, token: &str) -> Result<Invitation> {
    sqlx::query_as(OPEN)
        .bind(digest(token).as_slice())
        .bind(unix_now())
        .fetch_optional(c)
        .await?
        .ok_or(Error::NotFound)
}

pub async fn accept(
    tx: &mut Tx,
    homes: &dyn Homes,
    token: &str,
    username: &str,
    password_hash: &str,
) -> Result<User> {
    validate_username(username)?;
    let invitation: Invitation = sqlx::query_as(CLAIM)
        .bind(digest(token).as_slice())
        .bind(unix_now())
        .fetch_optional(tx.conn().await?)
        .await?
        .ok_or(Error::NotFound)?;
    let new = NewUser {
        username: username.to_owned(),
        display_name: invitation.display_name,
        email: Some(invitation.email),
        password: String::new(),
        is_admin: false,
        quota_bytes: invitation.quota_bytes,
    };
    let user = insert(homes, tx.conn().await?, &new, password_hash)
        .await
        .map_err(|error| error.or_exists(username))?;
    groups::join(tx.conn().await?, user.id, &invitation.group_ids).await?;
    Ok(user)
}
