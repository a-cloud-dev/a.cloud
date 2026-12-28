use acloud_api::CreatedAppToken;
use acloud_core::Cloud;
use axum::http::HeaderMap;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::{Failure, Result};
use crate::identity::{confirm, qr};
use crate::services::app_passwords::{phone_link, targets, view};
use crate::support::Account;
use crate::support::language;
use crate::support::props::lazy_page;

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required.message("required"), max_length(120).message("max_length::max"))]
    name: String,
    #[validate(max_length(120).message("max_length::max"))]
    app: Option<String>,
    #[serde(default)]
    phone: bool,
}

#[laravel::query]
pub struct Wanted {
    #[serde(rename = "for")]
    app: Option<String>,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(wanted): Query<Wanted>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let language = language::preferred(&headers, "en");
    Ok(inertia::render(
        "account/Apps",
        lazy_page(
            &["tokens", "apps", "chosen", "address"],
            token_data(Cloud::clone(&cloud), account.user.id, wanted.app, language),
        ),
    ))
}

async fn token_data(
    cloud: Cloud,
    user_id: i64,
    wanted: Option<String>,
    language: String,
) -> Result<Value> {
    let mut tokens = Vec::new();
    for token in cloud.tokens.list(user_id).await? {
        tokens.push(view(&cloud, &token, &language).await?);
    }
    let apps = targets(&cloud, &language).await?;
    let chosen = wanted.filter(|wanted| apps.iter().any(|app| app.id == *wanted));

    let address = laravel::config().app.url.trim_end_matches('/').to_owned();

    Ok(json!({ "tokens": tokens, "apps": apps, "chosen": chosen, "address": address }))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewToken>,
) -> Result<Response> {
    confirm::require(&session)?;
    let language = language::preferred(&headers, "en");
    let app = input.app.filter(|app| !app.is_empty());
    if let Some(app) = &app
        && !targets(&cloud, &language)
            .await?
            .iter()
            .any(|one| one.id == *app)
    {
        return Err(Failure::invalid("app", "this app takes no passwords"));
    }
    let (token, secret) = cloud
        .tokens
        .issue_for(account.user.id, &input.name, app.as_deref())
        .await?;
    let qr = if input.phone {
        let link = phone_link(&laravel::config().app.url, &account.user.username, &secret);
        Some(qr::data_uri(&link).ok_or_else(|| Failure::invalid("name", "qr_code"))?)
    } else {
        None
    };
    let created = CreatedAppToken {
        token: view(&cloud, &token, &language).await?,
        secret,
        qr,
    };

    Ok((StatusCode::CREATED, Json(created)).into_response())
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud.tokens.revoke(account.user.id, id).await?;

    Ok(Redirect::back())
}
