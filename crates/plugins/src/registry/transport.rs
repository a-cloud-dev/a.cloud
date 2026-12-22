use reqwest::header::{IF_NONE_MATCH, LOCATION};
use reqwest::{Client, Response, StatusCode};
use url::Url;

use crate::error::{PluginError, Result};

const MAX_REDIRECTS: usize = 3;

#[derive(Clone, Debug)]
pub(super) struct Transport {
    pub(super) origin: Client,
    pub(super) public: Client,
    pub(super) is_public: fn(&str) -> bool,
}

impl Transport {
    pub(super) async fn get(
        &self,
        registry: &str,
        url: &str,
        etag: Option<&str>,
    ) -> Result<Response> {
        let home = address(registry)?.origin();
        let mut next = address(url)?;
        for _ in 0..=MAX_REDIRECTS {
            let client = if next.origin() == home {
                &self.origin
            } else if (self.is_public)(next.as_str()) {
                &self.public
            } else {
                return Err(failed(
                    "an address points outside the registry and is not public",
                ));
            };
            let mut request = client.get(next.clone());
            if let Some(etag) = etag {
                request = request.header(IF_NONE_MATCH, etag);
            }
            let response = request
                .send()
                .await
                .map_err(|_| failed("the registry could not be reached"))?;
            if !is_redirect(response.status()) {
                return Ok(response);
            }
            next = response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|target| next.join(target).ok())
                .ok_or_else(|| failed("the registry redirected without an address"))?;
        }
        Err(failed("the registry redirected too often"))
    }

    pub(super) async fn file(&self, registry: &str, url: &str) -> Result<Response> {
        let response = self.get(registry, url, None).await?;
        require_success(&response)?;
        Ok(response)
    }
}

pub(super) fn require_success(response: &Response) -> Result<()> {
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    Err(failed(&format!(
        "the registry answered with HTTP {}",
        status.as_u16()
    )))
}

pub(super) async fn read_limited(
    mut response: Response,
    limit: u64,
    what: &str,
) -> Result<Vec<u8>> {
    let too_large = || failed(&format!("{what} is larger than {limit} bytes"));
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| failed(&format!("{what} could not be read")))?
    {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > limit {
            return Err(too_large());
        }
    }
    Ok(bytes)
}

pub(super) fn failed(reason: &str) -> PluginError {
    PluginError::Runtime(reason.to_owned())
}

fn address(url: &str) -> Result<Url> {
    Url::parse(url).map_err(|_| failed("an address of the registry is not a valid URL"))
}

fn is_redirect(status: StatusCode) -> bool {
    matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308)
}
