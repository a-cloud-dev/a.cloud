use std::collections::BTreeMap;

use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::transfers::guarded;
use acloud_core::users::User;
use acloud_people::position::{self, PositionChange};
use acloud_rights::zones::ClientAddress;
use axum::Extension;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::Download;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use super::account_passwords::check_current;
use super::file_content::client_of;
use crate::http::handlers::plugin_choices::{gifts, refused};
use crate::http::{Failure, Result};
use crate::identity::audit::{self, Actor, Object};
use crate::identity::confirm;
use crate::identity::login::Arrival;
use crate::support::{Account, by, data_export, retention};

const AVATAR_UPLOAD_LIMIT: usize = 1024 * 1024;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    #[validate(required.message("required"), max_length(128).message("max_length::max"))]
    display_name: String,
    email: Option<String>,
    #[serde(default)]
    time_zone: Option<String>,
    title: Option<String>,
    department: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct FirstTimeZoneInput {
    #[validate(required.message("required"))]
    time_zone: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct DeleteInput {
    #[serde(default)]
    password: Option<Password>,
    #[serde(default)]
    username: Option<String>,
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<ProfileInput>,
) -> Result<Redirect> {
    let user = account.user.id;
    if cloud.identity.links.list(user).await?.is_empty() {
        cloud
            .profiles
            .set_identity(user, &input.display_name, input.email.as_deref())
            .await?;
    }
    let position = PositionChange {
        title: input.title.clone(),
        department: input.department.clone(),
    };
    if position != PositionChange::default() {
        position::set_own(
            &cloud.db,
            &by::person(&cloud, user, by::client(input.request())),
            user,
            &position,
        )
        .await?;
    }
    cloud
        .profiles
        .set_time_zone(user, input.time_zone.as_deref().unwrap_or_default())
        .await?;

    Ok(Redirect::back())
}

pub async fn keep_first_time_zone(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<FirstTimeZoneInput>,
) -> Result<StatusCode> {
    cloud
        .profiles
        .keep_first_time_zone(account.user.id, &input.time_zone)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn avatar_store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    body: Body,
) -> Result<StatusCode> {
    let bytes = to_bytes(body, AVATAR_UPLOAD_LIMIT)
        .await
        .map_err(|_| Failure::invalid("avatar", "too_large"))?;
    let png = tokio::task::spawn_blocking(move || acloud_render::square_avatar(&bytes))
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        .map_err(|error| Error::invalid("avatar", error.to_string()))?;
    cloud.profiles.set_avatar(account.user.id, &png).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn avatar_destroy(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud.profiles.remove_avatar(account.user.id).await?;

    Ok(Redirect::back())
}

pub async fn avatar_show(
    Authenticated(_account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Response> {
    let avatar = cloud.profiles.avatar(id).await?.ok_or(Error::NotFound)?;
    let response = Response::builder()
        .header(header::CONTENT_TYPE, HeaderValue::from_static("image/png"))
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "private, max-age=0, must-revalidate")
        .header(header::ETAG, format!("\"{}\"", avatar.version))
        .body(Body::from(avatar.png))
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(response)
}

pub async fn export(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    address: Option<Extension<ClientAddress>>,
    request: Request,
) -> Result<Download> {
    let user = &account.user;
    let transfer = cloud
        .transfers
        .acquire(Some(user.id), &client_of(address))?;
    cloud.profiles.allow_export(user.id).await?;
    let preferences = cloud.notifications.enabled_apps(user.id).await?;
    let readings = gifts(&cloud)
        .readings_given_by(acloud_apps::DEFAULT_COMPONENT_SCOPE, user.id)
        .await
        .map_err(refused)?;
    let readings: Vec<_> = readings
        .into_iter()
        .map(|one| {
            serde_json::json!({
                "app": one.plugin_id,
                "kinds": one.kinds,
                "withShared": one.with_shared,
                "givenAt": one.given_at,
            })
        })
        .collect();
    let profile = serde_json::json!({
        "username": user.username,
        "displayName": user.display_name,
        "email": user.email,
        "title": user.title,
        "department": user.department,
        "timeZone": user.time_zone,
        "startPage": user.start_page,
        "createdAt": user.created_at,
        "appsThatReadAllFiles": readings,
        "notifications": preferences.into_iter().collect::<BTreeMap<_, _>>(),
    });
    let parts = data_export::stream(&cloud, user.id, &profile)
        .await
        .map_err(Error::from)?;
    audit::record(
        &cloud,
        &Arrival::of(&request),
        Actor::known(user.id, &user.username),
        "account.export",
        acloud_base::audit::Outcome::Ok,
        Object::user(user.id, &user.username),
        &[],
    )
    .await;

    Ok(
        Download::try_stream("my-data.zip", guarded(Box::pin(parts), transfer))
            .with_header("cache-control", "no-store"),
    )
}

pub(crate) async fn deletes_by_password(cloud: &Cloud, user: &User) -> Result<bool> {
    Ok(cloud.identity.links.has_password(user.id).await?
        && !cloud
            .identity
            .policy
            .refuses_password(user.is_admin)
            .await?)
}

pub async fn destroy(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<DeleteInput>,
) -> Result<Redirect> {
    let user = &account.user;
    if deletes_by_password(&cloud, user).await? {
        let password = input
            .password
            .as_ref()
            .ok_or_else(|| Failure::invalid("password", "required"))?;
        check_current(&cloud, user.id, password.as_str(), "password").await?;
    } else {
        if input.username.as_deref() != Some(user.username.as_str()) {
            return Err(Failure::invalid("username", "username_mismatch"));
        }
        confirm::require(&session)?;
    }
    let days = retention::deleted_account_days(&cloud).await?;
    cloud.users.remove_own(user.id, days).await?;
    audit::record(
        &cloud,
        &Arrival::of(input.request()),
        Actor::known(user.id, &user.username),
        "account.delete",
        acloud_base::audit::Outcome::Ok,
        Object::user(user.id, &user.username),
        &[],
    )
    .await;
    auth.logout().await?;

    Ok(Redirect::to("/login"))
}
