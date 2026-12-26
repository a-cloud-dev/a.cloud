use std::fmt::Debug;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;

use crate::dav::xml::write::escape_into;

const NOT_FOUND: &str = "Sabre\\DAV\\Exception\\NotFound";
const FORBIDDEN: &str = "Sabre\\DAV\\Exception\\Forbidden";
const CONFLICT: &str = "Sabre\\DAV\\Exception\\Conflict";
const BAD_REQUEST: &str = "Sabre\\DAV\\Exception\\BadRequest";
const PRECONDITION: &str = "Sabre\\DAV\\Exception\\PreconditionFailed";
const METHOD_NOT_ALLOWED: &str = "Sabre\\DAV\\Exception\\MethodNotAllowed";
const INSUFFICIENT_STORAGE: &str = "Sabre\\DAV\\Exception\\InsufficientStorage";
const NOT_IMPLEMENTED: &str = "Sabre\\DAV\\Exception\\NotImplemented";
const NOT_AUTHENTICATED: &str = "Sabre\\DAV\\Exception\\NotAuthenticated";
const UNSUPPORTED_MEDIA: &str = "Sabre\\DAV\\Exception\\UnsupportedMediaType";
const BAD_GATEWAY: &str = "Sabre\\DAV\\Exception\\BadGateway";
const UNAVAILABLE: &str = "Sabre\\DAV\\Exception\\ServiceUnavailable";
const TOO_MANY: &str = "OCA\\DAV\\Connector\\Sabre\\Exception\\TooManyRequests";
const UNSATISFIABLE: &str = "Sabre\\DAV\\Exception\\RequestedRangeNotSatisfiable";
const TOO_LARGE: &str = "Sabre\\DAV\\Exception\\PayloadTooLarge";
const LOCKED: &str = "Sabre\\DAV\\Exception\\Locked";
const INTERNAL: &str = "Sabre\\DAV\\Exception";
const AUTHENTICATE: &str = "Basic realm=\"a.cloud\", charset=\"UTF-8\"";
const RETRY_AFTER_SECONDS: &str = "60";
pub(crate) const ALLOWED_METHODS: &str = "OPTIONS, GET, HEAD, DELETE, PROPFIND, PUT, PROPPATCH, COPY, MOVE, REPORT, MKCOL, SEARCH, LOCK, UNLOCK";

#[derive(Debug)]
enum Extra {
    None,
    Authenticate,
    RetryAfter,
    Allow,
    ContentRange(u64),
    FiniteDepth,
}

#[derive(Debug)]
pub(crate) struct DavError {
    status: StatusCode,
    exception: &'static str,
    message: String,
    extra: Extra,
}

impl DavError {
    fn new(status: StatusCode, exception: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            exception,
            message: message.into(),
            extra: Extra::None,
        }
    }

    pub(crate) fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, NOT_FOUND, "File not found")
    }

    pub(crate) fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, FORBIDDEN, message)
    }

    pub(crate) fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, CONFLICT, message)
    }

    pub(crate) fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, BAD_REQUEST, message)
    }

    fn request_timeout() -> Self {
        Self::new(
            StatusCode::REQUEST_TIMEOUT,
            BAD_REQUEST,
            "The body stopped arriving",
        )
    }

    pub(crate) fn precondition_failed(message: impl Into<String>) -> Self {
        Self::new(StatusCode::PRECONDITION_FAILED, PRECONDITION, message)
    }

    pub(crate) fn insufficient_storage() -> Self {
        Self::new(
            StatusCode::INSUFFICIENT_STORAGE,
            INSUFFICIENT_STORAGE,
            "Insufficient storage",
        )
    }

    pub(crate) fn insufficient_storage_for(team_folder: &str) -> Self {
        Self::new(
            StatusCode::INSUFFICIENT_STORAGE,
            INSUFFICIENT_STORAGE,
            format!("The team folder {team_folder} is full"),
        )
    }

    pub(crate) fn answer_too_large() -> Self {
        Self::new(
            StatusCode::INSUFFICIENT_STORAGE,
            INSUFFICIENT_STORAGE,
            "The answer is too large, ask for fewer properties",
        )
    }

    pub(crate) fn not_implemented(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_IMPLEMENTED, NOT_IMPLEMENTED, message)
    }

    pub(crate) fn unsupported_media(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            UNSUPPORTED_MEDIA,
            message,
        )
    }

    pub(crate) fn bad_gateway(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_GATEWAY, BAD_GATEWAY, message)
    }

    pub(crate) fn payload_too_large(message: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, TOO_LARGE, message)
    }

    pub(crate) fn method_not_allowed(message: impl Into<String>) -> Self {
        let mut error = Self::new(StatusCode::METHOD_NOT_ALLOWED, METHOD_NOT_ALLOWED, message);
        error.extra = Extra::Allow;
        error
    }

    pub(crate) fn unauthorized() -> Self {
        let mut error = Self::new(
            StatusCode::UNAUTHORIZED,
            NOT_AUTHENTICATED,
            "No public access to this resource., Username or password was incorrect",
        );
        error.extra = Extra::Authenticate;
        error
    }

    pub(crate) fn throttled() -> Self {
        let mut error = Self::new(
            StatusCode::TOO_MANY_REQUESTS,
            TOO_MANY,
            "Too many failed attempts, try again later",
        );
        error.extra = Extra::RetryAfter;
        error
    }

    pub(crate) fn busy() -> Self {
        let mut error = Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            UNAVAILABLE,
            "The server is busy, try again shortly",
        );
        error.extra = Extra::RetryAfter;
        error
    }

    pub(crate) fn storage(is_write: bool) -> Self {
        let message = if is_write {
            "The file could not be stored. Try again later."
        } else {
            "The file could not be read. Try again later."
        };
        Self::new(StatusCode::BAD_GATEWAY, UNAVAILABLE, message)
    }

    pub(crate) fn locked() -> Self {
        Self::new(StatusCode::LOCKED, LOCKED, "The resource is locked")
    }

    pub(crate) fn unsatisfiable(size: u64) -> Self {
        let mut error = Self::new(
            StatusCode::RANGE_NOT_SATISFIABLE,
            UNSATISFIABLE,
            "The requested range cannot be satisfied",
        );
        error.extra = Extra::ContentRange(size);
        error
    }

    pub(crate) fn finite_depth() -> Self {
        let mut error = Self::new(
            StatusCode::FORBIDDEN,
            FORBIDDEN,
            "Depth infinity not supported",
        );
        error.extra = Extra::FiniteDepth;
        error
    }

    pub(crate) fn internal(error: &dyn Debug) -> Self {
        tracing::error!(error = ?error, "dav request failed");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            INTERNAL,
            "Internal Server Error",
        )
    }

    pub(crate) const fn status(&self) -> StatusCode {
        self.status
    }

    pub(crate) fn into_response(self) -> Response {
        let body = error_body(
            self.exception,
            &self.message,
            matches!(self.extra, Extra::FiniteDepth),
        );
        let mut response = Response::new(Body::from(body));
        *response.status_mut() = self.status;
        let headers = response.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/xml; charset=utf-8"),
        );
        match self.extra {
            Extra::Authenticate => {
                headers.insert(
                    header::WWW_AUTHENTICATE,
                    HeaderValue::from_static(AUTHENTICATE),
                );
            }
            Extra::RetryAfter => {
                headers.insert(
                    header::RETRY_AFTER,
                    HeaderValue::from_static(RETRY_AFTER_SECONDS),
                );
            }
            Extra::Allow => {
                headers.insert(header::ALLOW, HeaderValue::from_static(ALLOWED_METHODS));
            }
            Extra::ContentRange(size) => {
                if let Ok(value) = HeaderValue::from_str(&format!("bytes */{size}")) {
                    headers.insert(header::CONTENT_RANGE, value);
                }
            }
            Extra::FiniteDepth | Extra::None => {}
        }
        response
    }
}

impl From<acloud_base::Error> for DavError {
    fn from(error: acloud_base::Error) -> Self {
        use acloud_base::{BrokenBody, Error};
        match error {
            Error::NotFound => Self::not_found(),
            Error::Forbidden => Self::forbidden("Permission denied"),
            Error::Unauthorized => Self::unauthorized(),
            Error::ParentMissing => Self::conflict("Parent node does not exist"),
            Error::AlreadyExists(_) => Self::precondition_failed("The destination already exists"),
            Error::Invalid { .. } => Self::bad_request(error.to_string()),
            Error::QuotaExceeded => Self::insufficient_storage(),
            Error::TeamFolderFull(name) => Self::insufficient_storage_for(&name),
            Error::Throttled => Self::throttled(),
            Error::Busy => Self::busy(),
            Error::Locked => Self::locked(),
            Error::Changed => Self::precondition_failed("The file was modified in the meantime"),
            Error::Storage { is_write } => Self::storage(is_write),
            Error::Body(BrokenBody::TimedOut) => Self::request_timeout(),
            Error::Body(BrokenBody::CutShort) => Self::bad_request("The body ended early"),
            other => Self::internal(&other),
        }
    }
}

fn error_body(exception: &str, message: &str, finite_depth: bool) -> String {
    let mut body = String::with_capacity(256 + message.len());
    body.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    body.push_str("<d:error xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\">\n  <s:exception>");
    escape_into(&mut body, exception);
    body.push_str("</s:exception>\n  <s:message>");
    escape_into(&mut body, message);
    body.push_str("</s:message>\n");
    if finite_depth {
        body.push_str("  <d:propfind-finite-depth/>\n");
    }
    body.push_str("</d:error>\n");
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_escapes_message_and_names_exception() {
        let body = error_body(NOT_FOUND, "a <b> & c", false);
        assert!(body.contains("<s:exception>Sabre\\DAV\\Exception\\NotFound</s:exception>"));
        assert!(body.contains("<s:message>a &lt;b&gt; &amp; c</s:message>"));
    }

    #[test]
    fn finite_depth_body_has_precondition_element() {
        let response = DavError::finite_depth().into_response();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(error_body(FORBIDDEN, "x", true).contains("<d:propfind-finite-depth/>"));
    }

    #[test]
    fn unauthorized_carries_challenge() {
        let response = DavError::unauthorized().into_response();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()[header::WWW_AUTHENTICATE],
            "Basic realm=\"a.cloud\", charset=\"UTF-8\""
        );
    }

    #[test]
    fn core_errors_map_to_statuses() {
        use acloud_base::Error;
        assert_eq!(
            DavError::from(Error::QuotaExceeded).status(),
            StatusCode::INSUFFICIENT_STORAGE
        );
        assert_eq!(
            DavError::from(Error::Changed).status(),
            StatusCode::PRECONDITION_FAILED
        );
        assert_eq!(
            DavError::from(Error::ParentMissing).status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            DavError::from(Error::Throttled).status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            DavError::from(Error::from(sqlx::Error::PoolTimedOut)).status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            DavError::from(Error::WorkerStopped).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
