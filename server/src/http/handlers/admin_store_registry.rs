use acloud_api::PluginStoreView;
use acloud_catalog::{
    NewSource, SourceError, add_source, forget_token, set_token, sources, sync_source,
};
use acloud_core::Cloud;
use acloud_plugins::{PluginError, RegistryClient};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::handlers::admin_component_views::component_failure;
use crate::http::{Failure, Result};
use crate::services::catalog::at;
use crate::support::Account;
use crate::support::by;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RegistryInput {
    #[validate(required.message("required"))]
    name: String,
    #[validate(required.message("required"))]
    url: String,
    #[serde(default)]
    public_key_ed25519: Option<String>,
    #[validate(max_length(4096).message("max_length::max"))]
    token: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TokenInput {
    #[validate(required.message("required"), max_length(4096).message("max_length::max"))]
    token: String,
}

fn map_error(error: PluginError) -> Failure {
    match error {
        PluginError::InvalidManifest(msg)
        | PluginError::InvalidPackage(msg)
        | PluginError::InvalidSignature(msg) => Failure::invalid("registry", msg),
        PluginError::Token(fault) => Failure::invalid("token", fault.code()),
        PluginError::NotFound(_) => Failure::from(laravel::abort(404)),
        PluginError::Core(err) => Failure::from(err),
        other => Failure::invalid("registry", other.to_string()),
    }
}

pub async fn add_registry(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    input: ValidRequest<RegistryInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let new = NewSource {
        name: &input.name,
        url: &input.url,
        key: input.public_key_ed25519.as_deref().unwrap_or_default(),
        token: input
            .token
            .as_deref()
            .filter(|token| !token.trim().is_empty()),
    };
    add_source(&at(&cloud, &client), &operator.by(&cloud), new)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub async fn sync_registry(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &arrived);
    sync_source(&at(&cloud, &client), &operator.by(&cloud), &id)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

pub async fn set_registry_token(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    input: ValidRequest<TokenInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    set_token(
        &at(&cloud, &client),
        &operator.by(&cloud),
        &id,
        &input.token,
    )
    .await
    .map_err(refused)?;
    Ok(Redirect::back())
}

pub async fn forget_registry_token(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    client: Inject<RegistryClient>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = by::operator(&account, &arrived);
    forget_token(&at(&cloud, &client), &operator.by(&cloud), &id)
        .await
        .map_err(refused)?;
    Ok(Redirect::back())
}

fn refused(error: SourceError) -> Failure {
    match error {
        SourceError::Key => Failure::invalid("publicKeyEd25519", "invalid"),
        SourceError::Index(error) => map_error(error),
        SourceError::Date(fault) => Failure::invalid("registry", fault.code()),
        SourceError::Core(error) => error.into(),
        SourceError::Managed(error) => component_failure(error),
        other => Failure::invalid("registry", other.to_string()),
    }
}

pub(crate) async fn store_view(cloud: &Cloud) -> Result<PluginStoreView> {
    Ok(PluginStoreView {
        registries: sources(&mut *cloud.connection().await?).await?,
    })
}
