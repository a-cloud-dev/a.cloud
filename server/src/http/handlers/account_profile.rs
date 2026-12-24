use std::io::{Cursor, Write};

use acloud_core::{Cloud, Error};
use axum::body::{Body, to_bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::http::{Failure, Result};
use crate::identity::audit::{self, Actor, Object};
use crate::identity::login::Arrival;
use crate::support::{Account, pictures, retention};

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
    Valid(input): Valid<ProfileInput>,
) -> Result<Redirect> {
    let user = account.user.id;
    if cloud.identity.links.list(user).await?.is_empty() {
        cloud
            .profiles
            .set_identity(user, &input.display_name, input.email.as_deref())
            .await?;
    }
    cloud
        .profiles
        .set_time_zone(user, input.time_zone.as_deref().unwrap_or_default())
        .await?;

    Ok(Redirect::back())
}

pub async fn avatar_store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    body: Body,
) -> Result<StatusCode> {
    let bytes = to_bytes(body, AVATAR_UPLOAD_LIMIT)
        .await
        .map_err(|_| Failure::invalid("avatar", "too_large"))?;
    let png = tokio::task::spawn_blocking(move || pictures::square_avatar(&bytes))
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))??;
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

fn archive(
    account: &Account,
    zone: &str,
    export: &acloud_core::profile::Export,
    preferences: &[(String, bool)],
) -> std::result::Result<Vec<u8>, laravel::Error> {
    let failed = |error: &dyn std::fmt::Display| laravel::Error::msg(error.to_string());
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let user = &account.user;
    let profile = serde_json::json!({
        "username": user.username,
        "displayName": user.display_name,
        "email": user.email,
        "timeZone": zone,
        "startPage": user.start_page,
        "createdAt": user.created_at,
        "notifications": preferences.iter().cloned().collect::<std::collections::BTreeMap<_, _>>(),
    });
    zip.start_file("profile.json", options)
        .map_err(|e| failed(&e))?;
    zip.write_all(profile.to_string().as_bytes())
        .map_err(|e| failed(&e))?;
    let files: Vec<_> = export
        .files
        .iter()
        .map(|file| serde_json::json!({"id": file.id, "parentId": file.parent_id, "name": file.name, "isFolder": file.is_dir, "size": file.size, "modifiedAt": file.mtime}))
        .collect();
    zip.start_file("files.json", options)
        .map_err(|e| failed(&e))?;
    zip.write_all(serde_json::Value::Array(files).to_string().as_bytes())
        .map_err(|e| failed(&e))?;
    for (index, collection) in export.collections.iter().enumerate() {
        let extension = if collection.kind == "calendar" {
            "ics"
        } else {
            "vcf"
        };
        let folder = if collection.kind == "calendar" {
            "calendars"
        } else {
            "contacts"
        };
        zip.start_file(
            format!("{folder}/{}-{index}.{extension}", slug(&collection.name)),
            options,
        )
        .map_err(|e| failed(&e))?;
        zip.write_all(collection.body.as_bytes())
            .map_err(|e| failed(&e))?;
    }
    Ok(zip.finish().map_err(|e| failed(&e))?.into_inner())
}

fn slug(name: &str) -> String {
    let text: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = text.trim_matches('-');
    if trimmed.is_empty() {
        "collection".to_owned()
    } else {
        trimmed.chars().take(40).collect()
    }
}

pub async fn export(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Response> {
    cloud.profiles.allow_export(account.user.id)?;
    let bundle = cloud.profiles.export(account.user.id).await?;
    let zone = cloud.profiles.time_zone(account.user.id).await?;
    let preferences = cloud.notifications.enabled_apps(account.user.id).await?;
    let data = archive(&account, &zone, &bundle, &preferences)?;
    audit::record(
        &cloud,
        &Arrival::of(&request),
        Actor::known(account.user.id, &account.user.username),
        "account.export",
        acloud_core::identity::Outcome::Ok,
        Object::user(account.user.id, &account.user.username),
        &[],
    )
    .await;
    let response = Response::builder()
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/zip"),
        )
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"my-data.zip\"",
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(data))
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(response)
}

pub async fn destroy(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    input: ValidRequest<DeleteInput>,
) -> Result<Redirect> {
    let user = &account.user;
    if cloud.identity.links.has_password(user.id).await? {
        let password = input
            .password
            .as_ref()
            .ok_or_else(|| Failure::invalid("password", "required"))?;
        match cloud
            .users
            .verify_password_of(user.id, password.as_str())
            .await
        {
            Ok(_) => {}
            Err(Error::Unauthorized) => {
                return Err(Failure::invalid("password", "password_incorrect"));
            }
            Err(error) => return Err(error.into()),
        }
    } else if input.username.as_deref() != Some(user.username.as_str()) {
        return Err(Failure::invalid("username", "username_mismatch"));
    }
    let days = retention::deleted_account_days(&cloud).await?;
    cloud
        .users
        .remove(user.id, acloud_core::users::deletion::Fate::Keep, days)
        .await?;
    audit::record(
        &cloud,
        &Arrival::of(input.request()),
        Actor::known(user.id, &user.username),
        "account.delete",
        acloud_core::identity::Outcome::Ok,
        Object::user(user.id, &user.username),
        &[],
    )
    .await;
    auth.logout().await?;

    Ok(Redirect::to("/login"))
}
