use std::sync::Arc;

use acloud_base::Error;
use acloud_core::Cloud;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::auth::RequestGuard;
use laravel::http::Request;

use crate::support::Account;

pub struct AppPasswords {
    cloud: Arc<Cloud>,
}

impl AppPasswords {
    pub const fn new(cloud: Arc<Cloud>) -> Self {
        Self { cloud }
    }
}

impl RequestGuard for AppPasswords {
    type User = Account;

    async fn user(&self, request: &Request) -> laravel::Result<Option<Account>> {
        let Some((login, secret)) = basic_credentials(request) else {
            return Ok(None);
        };
        let client = request.ip().to_string();
        match self
            .cloud
            .tokens
            .authenticate(&login, &secret, &client)
            .await
        {
            Ok(user) => Ok(Some(self.cloud.users.credentials(user.id).await?.into())),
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
