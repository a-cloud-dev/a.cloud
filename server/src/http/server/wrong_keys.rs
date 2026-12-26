use acloud_base::Error;
use acloud_core::Cloud;
use acloud_rights::zones::ClientAddress;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub async fn count_them(State(cloud): State<Cloud>, request: Request, next: Next) -> Response {
    let brought_a_key = request.headers().contains_key(header::AUTHORIZATION);
    let client = request.extensions().get::<ClientAddress>().cloned();
    let response = next.run(request).await;
    let Some(client) = client else {
        return response;
    };
    if !brought_a_key || response.status() != StatusCode::UNAUTHORIZED {
        return response;
    }
    match cloud.tokens.count_agent_failure(&client.0).await {
        Ok(()) => response,
        Err(Error::Throttled) => StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(error) => {
            tracing::warn!(%error, "a wrong agent key could not be counted");
            response
        }
    }
}
