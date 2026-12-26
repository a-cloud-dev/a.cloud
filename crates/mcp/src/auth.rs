use acloud_base::Error;
use acloud_core::Cloud;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

#[derive(Clone)]
pub struct Guard {
    pub cloud: Cloud,
    pub app_url: String,
}

fn bearer(request: &Request) -> Option<String> {
    let value = request
        .headers()
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let (scheme, secret) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| secret.trim().to_owned())
}

pub fn challenge(app_url: &str) -> Response {
    let metadata = format!(
        "{}/.well-known/oauth-protected-resource",
        app_url.trim_end_matches('/')
    );
    let header_value = format!("Bearer realm=\"a.cloud agents\", resource_metadata=\"{metadata}\"");
    let mut response = StatusCode::UNAUTHORIZED.into_response();
    if let Ok(value) = HeaderValue::from_str(&header_value) {
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, value);
    }
    response
}

pub async fn require_agent(
    State(guard): State<Guard>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(secret) = bearer(&request) else {
        return challenge(&guard.app_url);
    };
    match guard.cloud.agents.authenticate(&secret).await {
        Ok(session) => {
            request.extensions_mut().insert(session);
            next.run(request).await
        }
        Err(Error::Unauthorized) => challenge(&guard.app_url),
        Err(error) => {
            tracing::warn!(%error, "agent authentication failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
