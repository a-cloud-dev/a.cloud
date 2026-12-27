use acloud_core::Cloud;
use acloud_runtime::{Caller, Error as Engine};
use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::Response;

use super::rules;
use crate::http::failure::BUSY_SECONDS;
use crate::services::component_runtime::{Answer, Flight, RuntimeFailure};
use crate::services::store::language;

const CHALLENGE: &str = "Basic realm=\"a.cloud\", charset=\"UTF-8\"";
const RETRY_AFTER_SECONDS: &str = "60";
const NEEDS_APP_PASSWORD: &str = "This needs an app password. Your normal password does not work here. \
    Create one in a.cloud under Account, Connected apps.";
const NEEDS_APP_PASSWORD_DE: &str = "Hier brauchst du ein App-Passwort. Dein normales Passwort \
    funktioniert hier nicht. Erstelle eines in a.cloud unter Konto, Verbundene Apps.";

fn locked_down(mut response: Response) -> Response {
    let headers = response.headers_mut();
    for (name, value) in rules::LOCKED_DOWN {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    response
}

fn empty(status: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = status;
    locked_down(response)
}

pub(super) fn refused(status: StatusCode) -> Response {
    let mut response = empty(status);
    let headers = response.headers_mut();
    if status == StatusCode::UNAUTHORIZED {
        headers.insert(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static(CHALLENGE),
        );
    }
    let wait = match status {
        StatusCode::TOO_MANY_REQUESTS => Some(RETRY_AFTER_SECONDS),
        StatusCode::SERVICE_UNAVAILABLE => Some(BUSY_SECONDS),
        _ => None,
    };
    if let Some(seconds) = wait {
        headers.insert(header::RETRY_AFTER, HeaderValue::from_static(seconds));
    }
    response
}

pub(super) fn not_entered(status: StatusCode, asked: &HeaderMap) -> Response {
    let mut response = refused(status);
    if status != StatusCode::UNAUTHORIZED {
        return response;
    }
    let text = match language::preferred(asked, "en").as_str() {
        "de" => NEEDS_APP_PASSWORD_DE,
        _ => NEEDS_APP_PASSWORD,
    };
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    *response.body_mut() = Body::from(text);
    response
}

pub(super) fn moved(target: &str) -> Response {
    let Ok(target) = HeaderValue::try_from(target) else {
        return refused(StatusCode::INTERNAL_SERVER_ERROR);
    };
    let mut response = empty(StatusCode::MOVED_PERMANENTLY);
    response.headers_mut().insert(header::LOCATION, target);
    response
}

pub(super) fn allowed(dav: HeaderValue, methods: &'static str) -> Response {
    let mut response = empty(StatusCode::OK);
    let headers = response.headers_mut();
    headers.insert(HeaderName::from_static("dav"), dav);
    headers.insert(header::ALLOW, HeaderValue::from_static(methods));
    response
}

pub(super) fn built(
    status: u16,
    headers: Vec<(String, String)>,
    location: Option<String>,
    body: (Body, Option<String>),
) -> Response {
    let Some(status) = StatusCode::from_u16(status)
        .ok()
        .filter(|status| status.is_success() || status.as_u16() >= 300)
        .filter(|status| status.as_u16() < 600)
    else {
        return refused(StatusCode::BAD_GATEWAY);
    };
    let (body, media_type) = body;
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let answered = response.headers_mut();
    for (name, value) in rules::answered(headers) {
        if name == header::CONTENT_TYPE {
            answered.insert(name, value);
        } else {
            answered.append(name, value);
        }
    }
    if !answered.contains_key(header::CONTENT_TYPE) {
        let kept = media_type.map(|kind| vec![("content-type".to_owned(), kind)]);
        for (name, value) in rules::answered(kept.unwrap_or_default()) {
            answered.insert(name, value);
        }
    }
    if let Some(location) = location.and_then(|value| HeaderValue::try_from(value).ok()) {
        answered.insert(header::LOCATION, location);
    }
    locked_down(response)
}

pub(super) async fn body(
    cloud: &Cloud,
    (flight, caller): (&Flight, &Caller),
    plugin: &str,
    answer: Answer,
) -> Result<(Body, Option<String>), StatusCode> {
    let id = match answer {
        Answer::Bytes(bytes) => return Ok((Body::from(bytes), None)),
        Answer::Made(lent) => {
            let stream = stored(cloud, &lent.content, lent.size).await?;
            return Ok((stream, Some(lent.media_type)));
        }
        Answer::Blob(id) => id,
    };
    let file = flight
        .kept_file(plugin, caller, &id)
        .await
        .map_err(|error| unexpected(&error))?
        .ok_or(StatusCode::BAD_GATEWAY)?;
    let size = u64::try_from(file.size).unwrap_or_default();
    let stream = stored(cloud, &file.blob, size).await?;
    Ok((stream, Some(file.media_type)))
}

async fn stored(cloud: &Cloud, content: &str, size: u64) -> Result<Body, StatusCode> {
    let stream = cloud
        .blobs
        .read(content, 0..size)
        .await
        .map_err(|error| unexpected(&error))?;
    Ok(Body::from_stream(stream))
}

fn unexpected(error: &dyn std::fmt::Display) -> StatusCode {
    tracing::warn!(%error, "cannot answer a served request");
    StatusCode::INTERNAL_SERVER_ERROR
}

pub(super) fn core_status(error: acloud_base::Error) -> StatusCode {
    use acloud_base::Error;
    match error {
        Error::Unauthorized => StatusCode::UNAUTHORIZED,
        Error::Forbidden => StatusCode::FORBIDDEN,
        Error::Throttled => StatusCode::TOO_MANY_REQUESTS,
        Error::Busy => StatusCode::SERVICE_UNAVAILABLE,
        other => unexpected(&other),
    }
}

pub(super) fn runtime_status(error: RuntimeFailure) -> StatusCode {
    match error {
        RuntimeFailure::Call(Engine::Denied(_)) => StatusCode::FORBIDDEN,
        RuntimeFailure::Call(Engine::Deadline) => StatusCode::GATEWAY_TIMEOUT,
        RuntimeFailure::Call(
            Engine::Overloaded(_) | Engine::Unavailable(_) | Engine::Cancelled,
        )
        | RuntimeFailure::NoApps
        | RuntimeFailure::NotServing
        | RuntimeFailure::Stopped => StatusCode::SERVICE_UNAVAILABLE,
        RuntimeFailure::NoEndpoint => StatusCode::NOT_FOUND,
        other => unexpected(&other),
    }
}
