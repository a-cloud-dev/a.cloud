use acloud_platform::LiveFeeds;
use acloud_runtime::{Caller, Identity};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::Json;
use laravel::http::sse::Event;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use super::stream;
use crate::http::handlers::plugin_files::path_of;
use crate::http::{Failure, Result};
use crate::support::plugin_page::Watched;

const LINK_MINUTES: i32 = 60;

#[derive(Debug, Clone, Serialize)]
pub struct Watching {
    url: String,
    key: String,
    watches: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct About {
    pub(super) drawn: i64,
    pub(super) watched: Vec<Watched>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Later {
    url: String,
    is_busy: bool,
}

pub(in crate::http::handlers) async fn address(
    plugin: &str,
    caller: &Caller,
    drawn: i64,
    watched: &[Watched],
) -> Result<Option<Watching>> {
    let Identity::User(viewer) = &caller.identity else {
        return Ok(None);
    };
    laravel::resolve::<LiveFeeds>()
        .await?
        .changes
        .listen()
        .await?;
    let about = About {
        drawn,
        watched: watched.to_vec(),
    };
    Ok(Some(Watching {
        url: about.signed((plugin, viewer))?,
        key: blake3::hash(&encode(&about.watched)?).to_hex().to_string(),
        watches: !about.watched.is_empty(),
    }))
}

impl About {
    pub(super) fn read(encoded: &str) -> Option<Self> {
        let bytes = URL_SAFE_NO_PAD.decode(encoded).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn signed(&self, (plugin, viewer): (&str, &str)) -> Result<String> {
        let encoded = URL_SAFE_NO_PAD.encode(encode(self)?);
        let parameters = (plugin, viewer, encoded.as_str());
        let signed =
            laravel::url::temporary_signed_route(stream, LINK_MINUTES.minutes(), parameters)?;
        path_of(&signed)
    }

    pub(super) fn later(&self, page: (&str, &str), is_busy: bool) -> Result<Event> {
        let url = self.signed(page)?;
        Ok(Event::new("later", Json(Later { url, is_busy })))
    }
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|error| Failure::from(laravel::Error::new(500, error)))
}
