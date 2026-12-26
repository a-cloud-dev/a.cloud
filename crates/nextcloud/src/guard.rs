use std::sync::Arc;

use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::users::User;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::auth::{Authenticatable, RequestGuard};
use laravel::hash::PasswordHash;
use laravel::http::Request;

#[derive(Clone, Debug)]
pub struct Client {
    pub user: Arc<User>,
}

impl Authenticatable for Client {
    type Id = i64;

    fn auth_id(&self) -> i64 {
        self.user.id
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

pub struct AppPasswords {
    cloud: Arc<Cloud>,
}

impl AppPasswords {
    pub const fn new(cloud: Arc<Cloud>) -> Self {
        Self { cloud }
    }
}

impl RequestGuard for AppPasswords {
    type User = Client;

    async fn user(&self, request: &Request) -> laravel::Result<Option<Client>> {
        let Some((login, secret)) = basic_credentials(request) else {
            return Ok(None);
        };
        let address = request.ip().to_string();
        let found = self.cloud.tokens.authenticate(&login, &secret, &address);
        match found.await {
            Ok(user) => Ok(Some(Client { user })),
            Err(Error::Unauthorized | Error::NotFound) => Ok(None),
            Err(Error::Throttled) => Err(laravel::abort(429)),
            Err(error) => Err(error.into()),
        }
    }
}

pub fn basic_credentials(request: &Request) -> Option<(String, String)> {
    let header = request.header("authorization")?;
    let encoded = header
        .strip_prefix("Basic ")
        .or_else(|| header.strip_prefix("basic "))?;
    let decoded = STANDARD.decode(encoded.trim()).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (login, secret) = text.split_once(':')?;

    Some((login.to_owned(), secret.to_owned()))
}
