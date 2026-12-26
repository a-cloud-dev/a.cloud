use acloud_api::{AppTokenView, CreatedAppToken};
use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::identity::confirm;
use crate::support::props::lazy_page;
use crate::support::{Account, views};

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required.message("required"), max_length(120).message("max_length::max"))]
    name: String,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/Apps",
        lazy_page(
            &["tokens"],
            token_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn token_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let tokens: Vec<AppTokenView> = cloud
        .tokens
        .list(user_id)
        .await?
        .iter()
        .map(views::token)
        .collect();

    Ok(json!({ "tokens": tokens }))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewToken>,
) -> Result<Response> {
    confirm::require(&session)?;
    let (token, secret) = cloud.tokens.issue(account.user.id, &input.name).await?;
    let created = CreatedAppToken {
        token: views::token(&token),
        secret,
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
