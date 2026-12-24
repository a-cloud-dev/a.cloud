use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    errcode: &'static str,
    message: String,
    extra: Option<Value>,
}

pub type ApiResult<T = Json<Value>> = Result<T, ApiError>;

impl ApiError {
    pub fn new(status: StatusCode, errcode: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            errcode,
            message: message.into(),
            extra: None,
        }
    }

    pub const fn status(&self) -> StatusCode {
        self.status
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub const fn errcode(&self) -> &'static str {
        self.errcode
    }

    #[must_use]
    pub fn with(mut self, extra: Value) -> Self {
        self.extra = Some(extra);
        self
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "M_FORBIDDEN", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "M_NOT_FOUND", message)
    }

    pub fn bad_json(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "M_BAD_JSON", message)
    }

    pub fn not_json(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "M_NOT_JSON", message)
    }

    pub fn missing_param(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "M_MISSING_PARAM", message)
    }

    pub fn invalid_param(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "M_INVALID_PARAM", message)
    }

    pub fn unrecognized() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "M_UNRECOGNIZED",
            "Unrecognized request",
        )
    }

    pub fn missing_token() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "M_MISSING_TOKEN",
            "Missing access token",
        )
    }

    pub fn unknown_token() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "M_UNKNOWN_TOKEN",
            "Unknown or expired access token",
        )
        .with(json!({ "soft_logout": false }))
    }

    pub fn too_large(message: impl Into<String>) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, "M_TOO_LARGE", message)
    }

    pub fn limited(retry_after_ms: u64) -> Self {
        Self::new(
            StatusCode::TOO_MANY_REQUESTS,
            "M_LIMIT_EXCEEDED",
            "Too many requests",
        )
        .with(json!({ "retry_after_ms": retry_after_ms }))
    }

    pub fn unknown(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "M_UNKNOWN", message)
    }

    pub fn chat_disabled() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "M_UNKNOWN",
            "Chat is not available on this server",
        )
    }
}

impl From<acloud_core::Error> for ApiError {
    fn from(error: acloud_core::Error) -> Self {
        use acloud_core::{BrokenBody, Error};
        match error {
            Error::NotFound => Self::not_found("Not found"),
            Error::Forbidden => Self::forbidden("You are not allowed to do that"),
            Error::Unauthorized => Self::forbidden("Invalid username or password"),
            Error::Throttled | Error::Busy => Self::limited(2000),
            Error::Invalid {
                field: "event",
                reason,
            } => Self::too_large(reason),
            Error::Invalid { field, reason } => Self::invalid_param(format!("{field}: {reason}")),
            Error::AlreadyExists(name) => Self::new(
                StatusCode::BAD_REQUEST,
                "M_EXCLUSIVE",
                format!("{name} already exists"),
            ),
            Error::Changed | Error::Locked => Self::new(
                StatusCode::CONFLICT,
                "M_UNKNOWN",
                "The room changed in the meantime, try again",
            ),
            Error::Body(broken) => {
                let status = match broken {
                    BrokenBody::TimedOut => StatusCode::REQUEST_TIMEOUT,
                    BrokenBody::CutShort => StatusCode::BAD_REQUEST,
                };
                Self::new(status, "M_UNKNOWN", broken.to_string())
            }
            other => {
                tracing::error!(error = %other, "matrix request failed");
                Self::unknown("Internal server error")
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = json!({ "errcode": self.errcode, "error": self.message });
        if let (Some(Value::Object(extra)), Some(object)) = (self.extra, body.as_object_mut()) {
            object.extend(extra);
        }
        (self.status, Json(body)).into_response()
    }
}
