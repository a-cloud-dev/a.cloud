use sqlx::PgPool;

use super::sso::SsoClaims;
use crate::Homes;
use crate::identity::Provider;
use crate::users::{NO_PASSWORD, NewUser, User, insert, validate_username};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const MAX_USERNAME: usize = 64;
const SUFFIX_TRIES: u32 = 50;
const FALLBACK_NAME: &str = "user";

pub(super) async fn create(
    homes: &dyn Homes,
    db: &PgPool,
    provider: &Provider,
    claims: &SsoClaims,
) -> Result<User> {
    let base = base_name(claims);
    let mut last = Error::invalid("username", "no free login name");
    for attempt in 0..SUFFIX_TRIES {
        let username = if attempt == 0 {
            base.clone()
        } else {
            let suffix = attempt.to_string();
            let keep = MAX_USERNAME - suffix.len();
            format!("{}{suffix}", base.chars().take(keep).collect::<String>())
        };
        match try_create(homes, db, provider, claims, &username).await {
            Ok(user) => return Ok(user),
            Err(Error::AlreadyExists(name)) if name == username => {
                last = Error::AlreadyExists(name);
            }
            Err(error) => return Err(error),
        }
    }
    Err(last)
}

async fn try_create(
    homes: &dyn Homes,
    db: &PgPool,
    provider: &Provider,
    claims: &SsoClaims,
    username: &str,
) -> Result<User> {
    validate_username(username)?;
    let new = NewUser {
        username: username.to_owned(),
        display_name: claims.display_name.clone().unwrap_or_default(),
        email: claims.email.clone().filter(|_| claims.email_verified),
        password: String::new(),
        is_admin: false,
        quota_bytes: None,
    };
    let mut tx = db.begin().await?;
    let user = insert(homes, &mut tx, &new, NO_PASSWORD).await?;
    sqlx::query(
        "INSERT INTO identities (user_id, provider_id, issuer, subject, email, created_at, last_login_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6)",
    )
    .bind(user.id)
    .bind(provider.id)
    .bind(&claims.issuer)
    .bind(&claims.subject)
    .bind(&new.email)
    .bind(unix_now())
    .execute(&mut *tx)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(failure) if failure.is_unique_violation() => Error::Changed,
        _ => Error::from(error),
    })?;
    tx.commit().await?;
    Ok(user)
}

fn base_name(claims: &SsoClaims) -> String {
    let candidate = claims
        .username
        .as_deref()
        .or_else(|| {
            claims
                .email
                .as_deref()
                .and_then(|email| email.split('@').next())
        })
        .unwrap_or(FALLBACK_NAME);
    let mut name: String = candidate
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || "._-@".contains(character) {
                character
            } else {
                '_'
            }
        })
        .take(MAX_USERNAME)
        .collect();
    if !name.starts_with(|first: char| first.is_ascii_alphanumeric()) {
        name.insert_str(0, FALLBACK_NAME);
        name.truncate(MAX_USERNAME);
    }
    name
}
