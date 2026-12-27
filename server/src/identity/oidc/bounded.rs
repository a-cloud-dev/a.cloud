use acloud_outbound::{Client, Refused};
use laravel::http::client::reqwest::header::ACCEPT;
use laravel::http::client::reqwest::{Method, RequestBuilder, Response};
use serde::de::DeserializeOwned;

use super::OidcError;

pub const MAX_BODY: usize = 1 << 20;
pub const JSON: &str = "application/json";

pub struct Bounded {
    status: u16,
    successful: bool,
    bytes: Vec<u8>,
}

impl Bounded {
    pub const fn status(&self) -> u16 {
        self.status
    }

    pub const fn successful(&self) -> bool {
        self.successful
    }

    pub fn json<T: DeserializeOwned>(&self) -> serde_json::Result<T> {
        serde_json::from_slice(&self.bytes)
    }
}

pub fn asked(http: &Client, url: &str) -> Result<RequestBuilder, Refused> {
    Ok(http.request(Method::GET, url)?.header(ACCEPT, JSON))
}

pub async fn read(mut response: Response, what: &str) -> Result<Bounded, OidcError> {
    let status = response.status().as_u16();
    let successful = response.status().is_success();
    let announced = response.content_length();
    if announced.is_some_and(|length| length > MAX_BODY as u64) {
        return Err(too_large(what));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| OidcError::Provider(format!("{what}: {error}")))?
    {
        if bytes.len() + chunk.len() > MAX_BODY {
            return Err(too_large(what));
        }
        bytes.extend_from_slice(&chunk);
    }

    Ok(Bounded {
        status,
        successful,
        bytes,
    })
}

fn too_large(what: &str) -> OidcError {
    OidcError::Provider(format!("{what} is too large"))
}
