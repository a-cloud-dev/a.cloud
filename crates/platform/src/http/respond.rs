use acloud_core::capabilities::CapabilityError;
use acloud_runtime::Val;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Response, Url};

use super::held::Share;
use super::send::failed;
use super::servers::{Entered, Right, while_allowed};
use super::{Exchange, Gateway};
use crate::blobs::shown;
use crate::convert::{case, record, string};

const MAX_HEADERS: usize = 100;
const MAX_HEADER_BYTES: usize = 32 * 1024;
const MAX_NAME: usize = 200;
const DEFAULT_TYPE: &str = "application/octet-stream";

fn headers(response: &Response) -> Val {
    let mut size = 0;
    let found = response
        .headers()
        .iter()
        .take(MAX_HEADERS)
        .map(|(name, value)| (name.as_str(), String::from_utf8_lossy(value.as_bytes())))
        .take_while(|(name, value)| {
            size += name.len() + value.len();
            size <= MAX_HEADER_BYTES
        })
        .map(|(name, value)| Val::Tuple(vec![string(name), string(value)]))
        .collect();
    Val::List(found)
}

fn file_name(url: &Url) -> String {
    let last = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .unwrap_or_default();
    let name: String = last
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_NAME / 4)
        .collect();
    if name.is_empty() {
        "download".into()
    } else {
        name
    }
}

fn media_type(response: &Response) -> String {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.len() <= 127)
        .unwrap_or(DEFAULT_TYPE)
        .to_owned()
}

impl Gateway {
    async fn read(
        &self,
        url: &Url,
        mut response: Response,
        share: &mut Share<'_>,
    ) -> Result<Vec<u8>, CapabilityError> {
        let mut content = Vec::new();
        let host = url.host_str().unwrap_or_default();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| failed(host, &error))?
        {
            if content.len() + chunk.len() > self.outbound.max_response {
                return Err(CapabilityError::Limit("the answer is too large".into()));
            }
            share.grow(chunk.len(), self.outbound.held_per_app)?;
            content.extend_from_slice(&chunk);
        }
        Ok(content)
    }

    pub(super) async fn answer(
        &self,
        exchange: &mut Exchange<'_>,
        url: &Url,
        response: Response,
        entered: Option<&Entered>,
    ) -> Result<Val, CapabilityError> {
        let status = response.status().as_u16();
        let sent_headers = headers(&response);
        let media_type = media_type(&response);
        let right = Right {
            capabilities: exchange.capabilities,
            invocation: exchange.invocation,
            entered,
        };
        let mut share = self.held.share(exchange.invocation);
        let reading = self.read(url, response, &mut share);
        let content = while_allowed(right, reading).await?;
        let body = if content.len() <= self.outbound.max_inline {
            case(
                "bytes",
                Val::List(content.into_iter().map(Val::U8).collect()),
            )
        } else {
            let mut upload = exchange
                .capabilities
                .blobs
                .start(&file_name(url), &media_type)?;
            upload.write(&content).await?;
            let stored = exchange
                .capabilities
                .blobs
                .finish(exchange.invocation, upload, exchange.blobs)
                .await?;
            case("blob", shown(stored))
        };
        Ok(record(vec![
            ("status", Val::U16(status)),
            ("headers", sent_headers),
            ("body", body),
        ]))
    }
}
