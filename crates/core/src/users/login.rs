use acloud_base::passwords::verify_hash;

use super::{Credentials, User, Users};
use crate::{Error, Result};

const DECOY_HASH: &str = "$2b$12$EixZaYVK1fsbw1ZfbX3OXePaWxn96p36WQoeG6Lruj3vjPGga31lW";

macro_rules! person_named {
    ($text:literal) => {
        concat!(
            "(SELECT id FROM users WHERE (email_confirmed AND lower(email) = lower(",
            $text,
            ")) OR lower(username) = lower(",
            $text,
            ") ORDER BY (email_confirmed AND lower(email) = lower(",
            $text,
            ")) DESC NULLS LAST LIMIT 1)"
        )
    };
}
pub(crate) use person_named;

#[derive(sqlx::FromRow)]
struct Login {
    #[sqlx(flatten)]
    user: User,
    password: String,
}

impl Users {
    pub async fn find_by_login(&self, login: &str) -> Result<User> {
        Ok(sqlx::query_as(concat!(
            "SELECT * FROM users WHERE id = ",
            person_named!("$1"),
            " AND NOT is_team AND deleted_at IS NULL"
        ))
        .bind(login)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn credentials_for_login(&self, login: &str) -> Result<Option<Credentials>> {
        Ok(sqlx::query_as(concat!(
            "SELECT * FROM users WHERE id = ",
            person_named!("$1"),
            " AND NOT is_disabled AND NOT is_team"
        ))
        .bind(login)
        .fetch_optional(&self.db)
        .await?)
    }

    pub async fn verify_password(&self, login: &str, password: &str) -> Result<User> {
        Ok(self.verify_login(login, password).await?.0)
    }

    pub(crate) async fn verify_login(&self, login: &str, password: &str) -> Result<(User, String)> {
        let found = sqlx::query_as(concat!(
            "SELECT * FROM users WHERE id = ",
            person_named!("$1"),
            " AND NOT is_disabled AND NOT is_team"
        ))
        .bind(login)
        .fetch_optional(&self.db)
        .await?;
        proven(found, password).await
    }

    pub async fn verify_password_of(&self, id: i64, password: &str) -> Result<User> {
        let found =
            sqlx::query_as("SELECT * FROM users WHERE id = $1 AND NOT is_disabled AND NOT is_team")
                .bind(id)
                .fetch_optional(&self.db)
                .await?;
        Ok(proven(found, password).await?.0)
    }
}

async fn proven(found: Option<Login>, password: &str) -> Result<(User, String)> {
    let hash = found
        .as_ref()
        .map_or_else(|| DECOY_HASH.to_owned(), |login| login.password.clone());
    let is_valid = verify_hash(password.to_owned(), hash).await?;
    found
        .filter(|_| is_valid)
        .map(|login| (login.user, login.password))
        .ok_or(Error::Unauthorized)
}
