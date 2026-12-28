use std::time::{Duration, Instant};

use axum::body::{Body, HttpBody};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use futures_util::StreamExt;

use super::{Bucket, Flaw, REST, SIGN_IN};

const PIECE: usize = 64 * 1024;
const BEFORE_THE_BREAK: usize = 8;
const TRICKLE: Duration = Duration::from_millis(100);
const SLOW: Duration = Duration::from_millis(400);
const FOREVER: Duration = Duration::from_secs(3600);

struct OpenRead(Bucket);

impl OpenRead {
    fn new(bucket: &Bucket) -> Self {
        bucket.held().open_reads += 1;
        Self(bucket.clone())
    }
}

impl Drop for OpenRead {
    fn drop(&mut self) {
        self.0.held().open_reads -= 1;
    }
}

impl Bucket {
    pub(super) async fn give(&self, key: &str, range: Option<&HeaderValue>) -> Response {
        *self.held().reads.entry(key.to_owned()).or_default() += 1;
        if self.flaw == Flaw::ReadsRedirect {
            return Redirect::to(SIGN_IN).into_response();
        }
        if self.flaw == Flaw::SlowReads {
            tokio::time::sleep(SLOW).await;
        }
        let answer = self.read(key, range);
        self.in_pieces(answer)
    }

    fn read(&self, key: &str, range: Option<&HeaderValue>) -> Response {
        let held = self.held();
        let Some(object) = held.objects.get(key) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let asked = range
            .and_then(|value| value.to_str().ok()?.strip_prefix("bytes=")?.split_once('-'))
            .and_then(|(first, last)| Some((first.parse().ok()?, last.parse::<usize>().ok()?)));
        let Some((first, last)) = asked else {
            return Body::from(object.clone()).into_response();
        };
        match object.get(first..object.len().min(last + 1)) {
            Some([]) => StatusCode::RANGE_NOT_SATISFIABLE.into_response(),
            Some(part) => {
                let last = first + part.len() - 1;
                let range = format!("bytes {first}-{last}/{}", object.len());
                let range = [("content-range", range)];
                (StatusCode::PARTIAL_CONTENT, range, part.to_vec()).into_response()
            }
            None => StatusCode::RANGE_NOT_SATISFIABLE.into_response(),
        }
    }

    fn in_pieces(&self, answer: Response) -> Response {
        let (pause, last) = match self.flaw {
            Flaw::ReadsBreak => (Duration::ZERO, BEFORE_THE_BREAK),
            Flaw::TricklingReads => (TRICKLE, usize::MAX),
            Flaw::HangingReads => (FOREVER, usize::MAX),
            Flaw::RestingReadsClose => (Duration::ZERO, usize::MAX),
            _ => return answer,
        };
        let most_rest = match self.flaw {
            Flaw::RestingReadsClose => REST,
            _ => Duration::MAX,
        };
        let mut asked = Instant::now();
        let open = OpenRead::new(self);
        let length = [("content-length", answer.body().size_hint().lower())];
        let length = length.map(|(name, size)| (name, size.to_string()));
        let pieces = answer.map(|body| {
            let pieces = body
                .into_data_stream()
                .flat_map(|whole| {
                    let mut whole = whole.unwrap_or_default();
                    let mut pieces = Vec::new();
                    while !whole.is_empty() {
                        pieces.push(whole.split_to(whole.len().min(PIECE)));
                    }
                    futures_util::stream::iter(pieces)
                })
                .enumerate()
                .then(move |(index, piece)| {
                    let _is_open = &open;
                    let has_rested = asked.elapsed() > most_rest;
                    asked = Instant::now();
                    async move {
                        tokio::time::sleep(pause).await;
                        if index < last && !has_rested {
                            Ok(piece)
                        } else {
                            Err(std::io::Error::other("the store broke off"))
                        }
                    }
                });
            Body::from_stream(pieces)
        });
        let range = pieces.headers().get("content-range").cloned();
        let range = range.map(|range| [("content-range", range)]);
        (pieces.status(), length, range, pieces.into_body()).into_response()
    }
}
