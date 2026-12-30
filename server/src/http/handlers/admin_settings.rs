use acloud_api::InstanceSettingsView;
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::instance::{InstanceChange, InstanceSettings};
use axum::body::{Body, to_bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use serde_json::{Value, json};

use crate::http::{Failure, Result};
use crate::support::Account;
use crate::support::{by, props::lazy_page};

const LOGO_UPLOAD_LIMIT: usize = 1024 * 1024;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    #[validate(required.message("required"), max_length(60).message("max_length::max"))]
    name: String,
    #[validate(required.message("required"))]
    language: String,
    #[validate(required.message("required"))]
    start_page: String,
    links_enabled: bool,
    link_expiry_days: i64,
    link_password_required: bool,
    nextcloud_clients: bool,
    #[serde(default)]
    own_position: bool,
}

fn view(found: InstanceSettings) -> InstanceSettingsView {
    InstanceSettingsView {
        name: found.name,
        language: found.language,
        start_page: found.start_page,
        links_enabled: found.links_enabled,
        link_expiry_days: found.link_expiry_days,
        link_password_required: found.link_password_required,
        nextcloud_clients: found.nextcloud_clients,
        own_position: found.own_position,
        logo_version: found.logo_version,
    }
}

pub async fn show(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Settings",
        lazy_page(&["settings"], settings_data(Cloud::clone(&cloud))),
    ))
}

async fn settings_data(cloud: Cloud) -> Result<Value> {
    let settings = view(cloud.instance.read().await?);

    Ok(json!({ "settings": settings }))
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<SettingsInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let change = InstanceChange {
        name: input.name,
        language: input.language,
        start_page: input.start_page,
        links_enabled: input.links_enabled,
        link_expiry_days: input.link_expiry_days,
        link_password_required: input.link_password_required,
        nextcloud_clients: input.nextcloud_clients,
        own_position: input.own_position,
    };
    cloud
        .instance
        .update(
            &by::person(&cloud, account.user.id, by::client(&arrived)),
            &change,
        )
        .await?;

    Ok(Redirect::back())
}

pub async fn logo_store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<StatusCode> {
    let client = by::client(&arrived);
    let bytes = to_bytes(arrived.into_http().into_body(), LOGO_UPLOAD_LIMIT)
        .await
        .map_err(|_| Failure::invalid("logo", "too_large"))?;
    let png = tokio::task::spawn_blocking(move || acloud_render::logo(&bytes))
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        .map_err(|error| Error::invalid("logo", error.to_string()))?;
    cloud
        .instance
        .set_logo(
            &by::person(&cloud, account.user.id, client),
            "image/png",
            &png,
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn logo_destroy(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let by = by::person(&cloud, account.user.id, by::client(&arrived));
    cloud.instance.remove_logo(&by).await?;

    Ok(Redirect::back())
}

pub async fn logo_show(cloud: Inject<Cloud>) -> Result<Response> {
    let logo = cloud.instance.logo().await?.ok_or(Error::NotFound)?;
    let response = Response::builder()
        .header(header::CONTENT_TYPE, HeaderValue::from_static("image/png"))
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .header(header::ETAG, format!("\"{}\"", logo.version))
        .body(Body::from(logo.bytes))
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(response)
}
