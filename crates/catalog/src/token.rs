use acloud_apps::registry_token;
use acloud_people::By;
use acloud_plugins::{PluginError, RegistryClient, RegistryToken, TokenFault};
use serde_json::{Value, json};

use super::At;
use super::sources::source;
use super::sync::{SourceError, sync};

pub async fn set_token(at: &At<'_>, by: &By<'_>, id: &str, token: &str) -> Result<(), SourceError> {
    let found = source(at, id).await?;
    let sealed = sealed(at, &found.url, token)?;
    let mut tx = at.db.begin();
    registry_token::set_token(&mut tx, (id, &found.url), &sealed, by).await?;
    tx.commit().await?;
    read_with_the_change(at, by, id).await
}

pub async fn forget_token(at: &At<'_>, by: &By<'_>, id: &str) -> Result<(), SourceError> {
    let mut tx = at.db.begin();
    registry_token::forget_token(&mut tx, id, by).await?;
    tx.commit().await?;
    read_with_the_change(at, by, id).await
}

async fn read_with_the_change(at: &At<'_>, by: &By<'_>, id: &str) -> Result<(), SourceError> {
    match sync(at, &source(at, id).await?, by).await {
        Err(SourceError::Core(error)) => Err(error.into()),
        _ => Ok(()),
    }
}

pub(crate) fn sealed(at: &At<'_>, url: &str, token: &str) -> Result<String, SourceError> {
    let checked = RegistryToken::new(url, token).map_err(PluginError::from)?;
    let bound = json!({ "origin": checked.origin(), "token": token.trim() });
    at.vault
        .seal(&bound.to_string())
        .map_err(|_| SourceError::Unsealed)
}

pub(crate) async fn client_for(
    at: &At<'_>,
    (id, url): (&str, &str),
) -> Result<RegistryClient, PluginError> {
    let kept = registry_token::sealed_token(&mut *at.db.connection().await?, (id, url)).await?;
    let token = kept.map(|sealed| opened(at, url, &sealed)).transpose()?;
    Ok(at.client.carrying(token))
}

fn opened(at: &At<'_>, url: &str, sealed: &str) -> Result<RegistryToken, TokenFault> {
    let plain = at.vault.open(sealed).map_err(|_| TokenFault::Unreadable)?;
    let bound: Value = serde_json::from_str(&plain).map_err(|_| TokenFault::Unreadable)?;
    let token = bound["token"].as_str().ok_or(TokenFault::Unreadable)?;
    let checked = RegistryToken::new(url, token)?;
    if bound["origin"].as_str() == Some(checked.origin().as_str()) {
        Ok(checked)
    } else {
        Err(TokenFault::Unreadable)
    }
}
