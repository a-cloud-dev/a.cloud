use std::sync::Arc;

use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::users::Credentials;
use laravel::auth::{Auth, Authenticatable, UserProvider};
use laravel::hash::PasswordHash;

use crate::support::Account;

tokio::task_local! {
    static READ_WITH_THE_SESSION: Option<Credentials>;
}

pub async fn signed_in(
    auth: &Auth<Account>,
    read: Option<Credentials>,
) -> laravel::Result<Option<Account>> {
    READ_WITH_THE_SESSION.scope(read, auth.user()).await
}

fn read_with_the_session(id: i64) -> Option<Credentials> {
    let is_the_person = |read: &&Credentials| read.user.id == id && !read.user.is_disabled;
    READ_WITH_THE_SESSION
        .try_with(|read| read.as_ref().filter(is_the_person).cloned())
        .ok()
        .flatten()
}

pub struct Accounts {
    cloud: Arc<Cloud>,
}

impl Accounts {
    pub const fn new(cloud: Arc<Cloud>) -> Self {
        Self { cloud }
    }
}

impl UserProvider for Accounts {
    type User = Account;

    async fn find(&self, id: &i64) -> laravel::Result<Option<Account>> {
        if let Some(read) = read_with_the_session(*id) {
            return Ok(Some(read.into()));
        }
        match self.cloud.users.credentials(*id).await {
            Ok(credentials) => Ok(Some(credentials.into())),
            Err(Error::NotFound) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    async fn find_for_login(&self, login: &str) -> laravel::Result<Option<Account>> {
        Ok(self
            .cloud
            .users
            .credentials_for_login(login)
            .await?
            .map(Account::from))
    }

    async fn update_password(
        &self,
        user: &Account,
        password: &PasswordHash,
    ) -> laravel::Result<()> {
        let Some(old) = user.auth_password() else {
            return Ok(());
        };
        self.cloud
            .users
            .set_password_hash(user.user.id, &old.0, &password.0)
            .await?;

        Ok(())
    }

    async fn update_remember_token(&self, user: &Account, token: &str) -> laravel::Result<()> {
        Ok(self
            .cloud
            .users
            .set_remember_token(user.user.id, token)
            .await?)
    }
}
