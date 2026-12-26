use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::{Value, json};

mod xml;

const V1_PREFIXES: [&str; 2] = ["/ocs/v1.php", "/index.php/ocs/v1.php"];
const UNAUTHENTICATED: u16 = 997;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    One,
    Two,
}

#[derive(Clone, Copy, Debug)]
pub struct Ocs {
    pub version: Version,
    pub is_json: bool,
}

impl Ocs {
    pub fn from_request(path: &str, query: Option<&str>, accept: Option<&str>) -> Self {
        let version = if V1_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) {
            Version::One
        } else {
            Version::Two
        };
        let requested = query.and_then(|query| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix("format="))
        });
        let is_json = match requested {
            Some(format) => format == "json",
            None => accept.is_some_and(|accept| accept.contains("application/json")),
        };

        Self { version, is_json }
    }

    pub fn ok(&self, data: impl Serialize) -> laravel::http::Response {
        let data = serde_json::to_value(data).unwrap_or(Value::Null);
        laravel::http::Response::new(self.respond(200, "OK", data))
    }

    pub fn failure(&self, status: u16, message: &str) -> laravel::http::Response {
        let code = if status == 401 {
            UNAUTHENTICATED
        } else {
            status
        };
        let mut response = self.respond(code, message, Value::Array(Vec::new()));
        if status == 401 {
            *response.status_mut() = StatusCode::UNAUTHORIZED;
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static("Basic realm=\"a.cloud\", charset=\"UTF-8\""),
            );
        }
        laravel::http::Response::new(response)
    }

    fn respond(&self, code: u16, message: &str, data: Value) -> Response {
        let is_ok = code == 200;
        let meta_code = if is_ok && self.version == Version::One {
            100
        } else {
            code
        };
        let status = if self.version == Version::Two {
            StatusCode::from_u16(code).unwrap_or(StatusCode::OK)
        } else {
            StatusCode::OK
        };
        let envelope = json!({
            "ocs": {
                "meta": {
                    "status": if is_ok { "ok" } else { "failure" },
                    "statuscode": meta_code,
                    "message": message,
                },
                "data": data,
            }
        });
        if self.is_json {
            return (status, axum::Json(envelope)).into_response();
        }
        let body = xml::document(&envelope);
        (
            status,
            [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
            body,
        )
            .into_response()
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Ocs {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let accept = parts
            .headers
            .get(header::ACCEPT)
            .and_then(|value| value.to_str().ok());

        Ok(Self::from_request(
            parts.uri.path(),
            parts.uri.query(),
            accept,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_one_uses_status_one_hundred_and_http_ok() {
        let ocs = Ocs::from_request("/ocs/v1.php/cloud/user", Some("format=json"), None);

        assert_eq!(ocs.version, Version::One);
        assert!(ocs.is_json);
        assert_eq!(ocs.ok(json!({})).status(), StatusCode::OK);
    }

    #[test]
    fn version_two_uses_the_status_as_http_status() {
        let ocs = Ocs::from_request("/ocs/v2.php/cloud/user", None, Some("application/json"));

        assert_eq!(
            ocs.failure(404, "Not found").status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(ocs.failure(401, "no").status(), StatusCode::UNAUTHORIZED);
    }
}
