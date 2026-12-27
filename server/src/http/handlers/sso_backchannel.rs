use acloud_core::Cloud;
use acloud_sso::Oidc;
use laravel::prelude::*;
use serde_json::json;

#[laravel::input]
#[validate(anyone)]
pub struct LogoutNotice {
    logout_token: Option<String>,
}

pub async fn store(
    Params(slug): Params<String>,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
    Valid(input): Valid<LogoutNotice>,
) -> laravel::Result<Response> {
    let Ok(provider) = cloud.identity.providers.find_by_slug(&slug).await else {
        return Ok(rejected());
    };
    let Some(token) = input.logout_token.as_deref() else {
        return Ok(rejected());
    };
    let Ok(notice) = oidc.verify_logout_token(&provider, token).await else {
        return Ok(rejected());
    };
    let ended = cloud
        .identity
        .sessions
        .end_for_subject(
            &notice.issuer,
            notice.subject.as_deref(),
            notice.session_id.as_deref(),
        )
        .await?;
    tracing::info!(ended, provider = %provider.slug, "back-channel logout");

    Ok(([("cache-control", "no-store")], Json(json!({}))).into_response())
}

fn rejected() -> Response {
    (
        StatusCode::BAD_REQUEST,
        [("cache-control", "no-store")],
        Json(json!({ "error": "invalid_request" })),
    )
        .into_response()
}
