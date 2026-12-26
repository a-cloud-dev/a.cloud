use std::sync::Arc;

use acloud_core::Cloud;
use acloud_core::users::User;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::dav::error::DavError;
use acloud_rights::zones::ClientAddress;

const UNKNOWN_CLIENT: &str = "unknown";

pub(crate) fn credentials(header: &str) -> Result<(String, String), DavError> {
    let (scheme, encoded) = header.split_once(' ').ok_or_else(DavError::unauthorized)?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return Err(DavError::unauthorized());
    }
    let decoded = STANDARD
        .decode(encoded.trim())
        .map_err(|_| DavError::unauthorized())?;
    let text = String::from_utf8(decoded).map_err(|_| DavError::unauthorized())?;
    let (login, secret) = text.split_once(':').ok_or_else(DavError::unauthorized)?;
    if login.is_empty() {
        return Err(DavError::unauthorized());
    }
    Ok((login.to_owned(), secret.to_owned()))
}

pub(crate) async fn authenticate(cloud: &Cloud, parts: &Parts) -> Result<Arc<User>, DavError> {
    let header = parts
        .headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(DavError::unauthorized)?;
    let (login, secret) = credentials(header)?;
    let client = parts
        .extensions
        .get::<ClientAddress>()
        .map_or(UNKNOWN_CLIENT, |address| address.0.as_str());
    Ok(cloud.tokens.authenticate(&login, &secret, client).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_basic_credentials_with_colons_in_the_secret() {
        let header = format!("Basic {}", STANDARD.encode("alice:pa:ss"));
        assert_eq!(
            credentials(&header).unwrap(),
            ("alice".to_owned(), "pa:ss".to_owned())
        );
    }

    #[test]
    fn scheme_is_case_insensitive() {
        let header = format!("bAsIc {}", STANDARD.encode("a:b"));
        assert!(credentials(&header).is_ok());
    }

    #[test]
    fn refuses_bearer_garbage_and_empty_login() {
        assert!(credentials("Bearer abcdef").is_err());
        assert!(credentials("Basic !!!").is_err());
        assert!(credentials("Basic").is_err());
        assert!(credentials(&format!("Basic {}", STANDARD.encode("nocolon"))).is_err());
        assert!(credentials(&format!("Basic {}", STANDARD.encode(":secret"))).is_err());
    }
}
