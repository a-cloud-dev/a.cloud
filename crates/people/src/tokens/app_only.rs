use super::{TOKEN_LENGTH, Tokens};
use crate::guesses::Place;
use crate::users::User;
use acloud_base::secret::{digest, unix_now};
use acloud_base::{Error, Result};

const CLAIM: &str = include_str!("../../sql/claim.sql");
const NEEDS_OWN: &str = include_str!("../../sql/needs_own_password.sql");

#[derive(sqlx::FromRow)]
pub(super) struct Claimed {
    #[sqlx(flatten)]
    pub(super) user: User,
    pub(super) token_id: i64,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Opens<'a> {
    Account,
    App(&'a str),
    AppOrAccount(&'a str),
}

impl<'a> Opens<'a> {
    const fn app(self) -> Option<&'a str> {
        match self {
            Self::Account => None,
            Self::App(app) | Self::AppOrAccount(app) => Some(app),
        }
    }
}

impl Tokens {
    pub async fn authenticate_app_token(
        &self,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<(User, i64)> {
        self.enter(Opens::Account, login, secret, client).await
    }

    pub async fn authenticate_for_app(
        &self,
        app: &str,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<(User, i64)> {
        self.enter(Opens::App(app), login, secret, client).await
    }

    pub async fn authenticate_for_path_of(
        &self,
        app: &str,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<(User, i64)> {
        self.enter(Opens::AppOrAccount(app), login, secret, client)
            .await
    }

    async fn enter(
        &self,
        opens: Opens<'_>,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<(User, i64)> {
        let attempt = self.count_login(login, client).await?;
        let claimed = self.claim(opens, login, secret, client).await?;
        let claimed = claimed.ok_or(Error::Unauthorized)?;
        self.forgive(&attempt).await?;
        Ok((claimed.user, claimed.token_id))
    }

    pub async fn is_app_token_active(&self, user_id: i64, token_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM app_tokens t JOIN users u ON u.id = t.user_id \
             WHERE t.id = $1 AND t.user_id = $2 AND NOT u.is_disabled)",
        )
        .bind(token_id)
        .bind(user_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn withdrawn_app_tokens(&self, token_ids: &[i64]) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM unnest($1::bigint[]) AS id WHERE NOT EXISTS (
                 SELECT 1 FROM app_tokens t JOIN users u ON u.id = t.user_id
                 WHERE t.id = id.id AND NOT u.is_disabled)",
        )
        .bind(token_ids)
        .fetch_all(&self.db)
        .await?)
    }

    pub(super) async fn claim(
        &self,
        opens: Opens<'_>,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<Option<Claimed>> {
        if secret.len() != TOKEN_LENGTH {
            return Ok(None);
        }
        let hash = digest(secret);
        let claimed: Option<Claimed> = sqlx::query_as(CLAIM)
            .bind(hash.as_slice())
            .bind(login)
            .bind(unix_now())
            .bind(client.chars().take(64).collect::<String>())
            .bind(opens.app())
            .bind(matches!(opens, Opens::AppOrAccount(_)))
            .fetch_optional(&self.db)
            .await?;
        if let (None, Some(app)) = (&claimed, opens.app()) {
            sqlx::query(NEEDS_OWN)
                .bind(hash.as_slice())
                .bind(login)
                .bind(app)
                .bind(unix_now())
                .execute(&self.db)
                .await?;
        }
        if let Some(found) = &claimed {
            let places: Vec<Place> = Place::app_network(client).into_iter().collect();
            self.guesses
                .know_by_app_password(found.user.id, found.token_id, &places)
                .await?;
        }
        Ok(claimed)
    }
}
