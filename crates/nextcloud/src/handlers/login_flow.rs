use acloud_core::Cloud;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::errors::refused;

#[laravel::input]
#[validate(anyone)]
pub struct Poll {
    token: Option<String>,
}

#[laravel::query]
pub struct PollQuery {
    token: Option<String>,
}

pub async fn store(
    cloud: Inject<Cloud>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let client = request
        .header("user-agent")
        .unwrap_or("unknown client")
        .to_owned();
    let flow = cloud
        .tokens
        .start_flow(&client, &request.ip().to_string())
        .await
        .map_err(refused)?;
    let url = &laravel::config().app.url;

    Ok(Json(json!({
        "poll": {
            "token": flow.poll_token,
            "endpoint": format!("{url}/index.php/login/v2/poll"),
        },
        "login": format!("{url}/login/flow/{}", flow.login_token),
    })))
}

pub async fn poll(
    cloud: Inject<Cloud>,
    Query(query): Query<PollQuery>,
    input: ValidRequest<Poll>,
) -> laravel::Result<Response> {
    let Some(token) = input.token.clone().or(query.token) else {
        return Ok((StatusCode::NOT_FOUND, Json(json!([]))).into_response());
    };
    match cloud.tokens.poll_flow(&token).await {
        Ok((user, secret)) => {
            let body = json!({
                "server": laravel::config().app.url,
                "loginName": user.username,
                "appPassword": secret,
            });
            Ok(Json(body).into_response())
        }
        Err(acloud_base::Error::NotFound) => {
            Ok((StatusCode::NOT_FOUND, Json(json!([]))).into_response())
        }
        Err(error) => Err(refused(error)),
    }
}
