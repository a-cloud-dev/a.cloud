use std::time::Duration;

use reqwest::header::{ACCEPT, LOCATION};
use reqwest::{Client, Url};
use url::Host;

use crate::http::Outbound;

const MAX_BYTES: usize = 8 << 20;
const MAX_REDIRECTS: usize = 3;
const PATIENCE: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("this address is not allowed")]
    Refused,
    #[error("the picture cannot be loaded")]
    Failed,
}

pub struct Pictures {
    client: Client,
    port: u16,
}

pub struct Picture {
    pub media_type: &'static str,
    pub data: Vec<u8>,
}

pub fn sniffed(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if data.len() > 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

impl Pictures {
    pub fn new(outbound: &Outbound) -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: outbound.client()?,
            port: outbound.port,
        })
    }

    fn checked(&self, mut url: Url) -> Result<Url, PictureError> {
        if url.scheme() == "http" {
            url.set_scheme("https")
                .map_err(|()| PictureError::Refused)?;
        }
        let is_named = matches!(url.host(), Some(Host::Domain(_)));
        let is_plain = url.username().is_empty() && url.password().is_none();
        if url.scheme() != "https"
            || !is_named
            || !is_plain
            || url.port_or_known_default() != Some(self.port)
        {
            return Err(PictureError::Refused);
        }
        Ok(url)
    }

    async fn follow(&self, mut url: Url) -> Result<Vec<u8>, PictureError> {
        for _ in 0..=MAX_REDIRECTS {
            let mut response = self
                .client
                .get(url.clone())
                .header(ACCEPT, "image/png, image/jpeg, image/gif, image/webp")
                .send()
                .await
                .map_err(|_| PictureError::Failed)?;
            if response.status().is_redirection() {
                let target = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| url.join(value).ok())
                    .ok_or(PictureError::Failed)?;
                url = self.checked(target)?;
                continue;
            }
            let fits = response
                .content_length()
                .is_none_or(|n| n <= MAX_BYTES as u64);
            if !response.status().is_success() || !fits {
                return Err(PictureError::Failed);
            }
            let mut data = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|_| PictureError::Failed)? {
                if data.len() + chunk.len() > MAX_BYTES {
                    return Err(PictureError::Failed);
                }
                data.extend_from_slice(&chunk);
            }
            return Ok(data);
        }
        Err(PictureError::Failed)
    }

    pub async fn fetch(&self, address: &str) -> Result<Picture, PictureError> {
        let url = Url::parse(address.trim()).map_err(|_| PictureError::Refused)?;
        let url = self.checked(url)?;
        let data = tokio::time::timeout(PATIENCE, self.follow(url))
            .await
            .map_err(|_| PictureError::Failed)??;
        let media_type = sniffed(&data).ok_or(PictureError::Failed)?;
        Ok(Picture { media_type, data })
    }
}
