use acloud_outbound::Client;
use reqwest::header::{ACCEPT, AUTHORIZATION, IF_NONE_MATCH, LOCATION};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use url::{Origin, Url};

use super::token::{RegistryToken, TokenFault};
use crate::error::{PluginError, Result};

const MAX_REDIRECTS: usize = 3;
const GITHUB: &str = "https://api.github.com";
const GITHUB_FILE: &str = "application/vnd.github.raw+json";

#[derive(Clone, Debug)]
pub(super) struct Transport {
    pub(super) origin: Client,
    pub(super) public: Client,
    pub(super) token: Option<RegistryToken>,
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
        let token = self.token.as_ref().filter(|_| next.origin() == home);
        let mut token = token.and_then(|token| token.header_for(&next));
        for _ in 0..=MAX_REDIRECTS {
            let mut request = self.request(&home, &next)?;
            if let Some(etag) = etag {
                request = request.header(IF_NONE_MATCH, etag);
            }
            let sent = token.take();
            let is_known = sent.is_some();
            if let Some(token) = sent {
                request = request.header(AUTHORIZATION, token);
            }
            let response = request
                .send()
                .await
                .map_err(|_| failed("the registry could not be reached"))?;
            if !is_redirect(response.status()) {
                let asks_for_one = self.token.is_none() && next.origin() == home;
                return match refusal(response.status(), is_known, asks_for_one) {
                    Some(fault) => Err(fault.into()),
                    None => Ok(response),
                };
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

    fn request(&self, home: &Origin, target: &Url) -> Result<RequestBuilder> {
        let client = if target.origin() == *home {
            &self.origin
        } else {
            &self.public
        };
        let request = client
            .request(Method::GET, target.as_str())
            .map_err(|_| failed("an address points outside the registry and is not public"))?;
        Ok(if target.origin().ascii_serialization() == GITHUB {
            request.header(ACCEPT, GITHUB_FILE)
        } else {
            request
        })
    }

    pub(super) async fn file(&self, registry: &str, url: &str) -> Result<Response> {
        let response = self.get(registry, url, None).await?;
        require_success(&response)?;
        Ok(response)
    }
}

fn refusal(status: StatusCode, is_known: bool, asks_for_one: bool) -> Option<TokenFault> {
    match (status.as_u16(), is_known) {
        (401, true) => Some(TokenFault::Refused),
        (401, false) if asks_for_one => Some(TokenFault::Needed),
        (403, true) => Some(TokenFault::Forbidden),
        (404, true) => Some(TokenFault::Unseen),
        _ => None,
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
