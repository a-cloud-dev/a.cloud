use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::Request;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use futures_util::StreamExt;

mod copying;
mod signing;

use copying::SOURCE;
use signing::is_signed;

pub const NAME: &str = "test";
pub const REGION: &str = "test-1";
pub const ACCESS_KEY: &str = "test-access";
pub const SECRET_KEY: &str = "test-secret";
const PAGE: usize = 2;
const SIGN_IN: &str = "/sign-in";
const FOREVER: Duration = Duration::from_secs(3600);
const PIECE: usize = 64 * 1024;
const BEFORE_THE_BREAK: usize = 8;
const TRICKLE: Duration = Duration::from_millis(100);
const SLOW: Duration = Duration::from_millis(400);
const MOST_PARTS: u32 = 10_000;
const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Flaw {
    #[default]
    Nothing,
    SecondPartFails,
    SecondPartHangs,
    SecondCopyFails,
    CompletionFails,
    SlowReads,
    ReadsBreak,
    TricklingReads,
    HangingReads,
    PutsRedirect,
    ReadsRedirect,
    EmptyCompletion,
}

struct Unfinished {
    key: String,
    initiated: String,
    parts: BTreeMap<u32, Bytes>,
}

#[derive(Default)]
struct Held {
    objects: BTreeMap<String, Vec<u8>>,
    unfinished: BTreeMap<String, Unfinished>,
    largest_request: usize,
    parts: u32,
    copied: u32,
    reads: BTreeMap<String, u32>,
    open_reads: usize,
}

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

#[derive(Clone, Default)]
pub struct Bucket {
    held: Arc<Mutex<Held>>,
    smallest_part: usize,
    flaw: Flaw,
}

impl Bucket {
    pub fn new(smallest_part: usize, flaw: Flaw) -> Self {
        Self {
            smallest_part,
            flaw,
            ..Self::default()
        }
    }

    pub async fn serve(&self) -> std::io::Result<String> {
        let bucket = self.clone();
        let router = Router::new().fallback(move |request| {
            let bucket = bucket.clone();
            async move { bucket.answer(request).await }
        });
        serve(router).await
    }

    pub fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.held().objects.get(key).cloned()
    }

    pub fn place(&self, key: &str, content: Vec<u8>) {
        self.held().objects.insert(key.to_owned(), content);
    }

    pub fn shorten(&self, length: usize) {
        let mut held = self.held();
        held.objects
            .values_mut()
            .for_each(|object| object.truncate(length));
    }

    pub fn sizes(&self) -> Vec<usize> {
        self.held().objects.values().map(Vec::len).collect()
    }

    pub fn unfinished(&self) -> Vec<String> {
        self.held().unfinished.keys().cloned().collect()
    }

    pub fn largest_request(&self) -> usize {
        self.held().largest_request
    }

    pub fn parts(&self) -> u32 {
        self.held().parts
    }

    pub fn copied(&self) -> u32 {
        self.held().copied
    }

    pub fn reads(&self, key: &str) -> u32 {
        self.held().reads.get(key).copied().unwrap_or_default()
    }

    pub fn open_reads(&self) -> usize {
        self.held().open_reads
    }

    pub fn begin(&self, key: &str, initiated: &str) -> String {
        let mut held = self.held();
        let id = format!("{:04}+/<&>", held.unfinished.len());
        let upload = Unfinished {
            key: key.to_owned(),
            initiated: initiated.to_owned(),
            parts: BTreeMap::new(),
        };
        held.unfinished.insert(id.clone(), upload);
        id
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn answer(&self, request: Request) -> Response {
        let (head, body) = request.into_parts();
        let body = axum::body::to_bytes(body, usize::MAX)
            .await
            .unwrap_or_default();
        if head.uri.path() == SIGN_IN {
            return "please sign in".into_response();
        }
        if !is_signed(&head, &body) {
            return StatusCode::FORBIDDEN.into_response();
        }
        let query: BTreeMap<String, String> =
            url::form_urlencoded::parse(head.uri.query().unwrap_or_default().as_bytes())
                .into_owned()
                .collect();
        let path = percent_encoding::percent_decode_str(head.uri.path()).decode_utf8_lossy();
        let key = path.trim_start_matches(&format!("/{NAME}/")).to_owned();
        let part = query.get("partNumber").and_then(|text| text.parse().ok());
        match (head.method, query.get("uploadId"), part) {
            (Method::GET, None, None) if query.contains_key("uploads") => self.list(&query),
            (Method::GET, ..) => {
                *self.held().reads.entry(key.clone()).or_default() += 1;
                if self.flaw == Flaw::ReadsRedirect {
                    return Redirect::to(SIGN_IN).into_response();
                }
                if self.flaw == Flaw::SlowReads {
                    tokio::time::sleep(SLOW).await;
                }
                let answer = self.read(&key, head.headers.get("range"));
                self.in_pieces(answer)
            }
            (Method::POST, None, None) => {
                let id = self.begin(&key, "2999-01-01T00:00:00.000Z");
                format!("<Result><UploadId>{}</UploadId></Result>", escaped(&id)).into_response()
            }
            (Method::POST, Some(id), None) => self.complete(id, &String::from_utf8_lossy(&body)),
            (Method::PUT, Some(id), Some(number)) if head.headers.contains_key(SOURCE) => {
                self.copy_part(id, number, &head.headers)
            }
            (Method::PUT, Some(id), Some(number)) => self.take_part(id, number, body).await,
            (Method::PUT, None, None) if self.flaw == Flaw::PutsRedirect => {
                Redirect::to(SIGN_IN).into_response()
            }
            (Method::PUT, None, None) => {
                let tag = tag(&body);
                self.held().objects.insert(key, body.to_vec());
                ([("etag", tag)], "").into_response()
            }
            (Method::DELETE, Some(id), None) => match self.held().unfinished.remove(id) {
                Some(_) => StatusCode::NO_CONTENT.into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            },
            (Method::DELETE, None, None) => {
                self.held().objects.remove(&key);
                StatusCode::NO_CONTENT.into_response()
            }
            _ => StatusCode::BAD_REQUEST.into_response(),
        }
    }

    fn in_pieces(&self, answer: Response) -> Response {
        let (pause, last) = match self.flaw {
            Flaw::ReadsBreak => (Duration::ZERO, BEFORE_THE_BREAK),
            Flaw::TricklingReads => (TRICKLE, usize::MAX),
            Flaw::HangingReads => (FOREVER, usize::MAX),
            _ => return answer,
        };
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
                    async move {
                        tokio::time::sleep(pause).await;
                        if index < last {
                            Ok(piece)
                        } else {
                            Err(std::io::Error::other("the store broke off"))
                        }
                    }
                });
            Body::from_stream(pieces)
        });
        (pieces.status(), length, pieces.into_body()).into_response()
    }

    async fn take_part(&self, id: &str, number: u32, body: Bytes) -> Response {
        if number == 2 && self.flaw == Flaw::SecondPartFails {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        if number == 2 && self.flaw == Flaw::SecondPartHangs {
            return std::future::pending().await;
        }
        let mut held = self.held();
        held.parts += 1;
        held.largest_request = held.largest_request.max(body.len());
        let Some(upload) = held
            .unfinished
            .get_mut(id)
            .filter(|_| (1..=MOST_PARTS).contains(&number))
        else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        let tag = tag(&body);
        upload.parts.insert(number, body);
        ([("etag", tag)], "").into_response()
    }

    fn complete(&self, id: &str, listed: &str) -> Response {
        if self.flaw == Flaw::EmptyCompletion {
            return StatusCode::OK.into_response();
        }
        let mut held = self.held();
        let expected = held.unfinished.get(id).map(|upload| {
            upload
                .parts
                .iter()
                .map(|(number, body)| {
                    format!(
                        "<Part><PartNumber>{number}</PartNumber><ETag>{}</ETag></Part>",
                        tag(body)
                    )
                })
                .collect::<String>()
        });
        let is_too_small = held.unfinished.get(id).is_some_and(|upload| {
            upload
                .parts
                .values()
                .rev()
                .skip(1)
                .any(|body| body.len() < self.smallest_part)
        });
        let wanted = expected
            .map(|parts| format!("<CompleteMultipartUpload>{parts}</CompleteMultipartUpload>"));
        if self.flaw == Flaw::CompletionFails || is_too_small || wanted.as_deref() != Some(listed) {
            return "<?xml version=\"1.0\"?><Error><Code>InternalError</Code></Error>"
                .into_response();
        }
        if let Some(upload) = held.unfinished.remove(id) {
            let parts: Vec<Bytes> = upload.parts.into_values().collect();
            held.objects.insert(upload.key, parts.concat());
        }
        "<CompleteMultipartUploadResult/>".into_response()
    }

    fn list(&self, query: &BTreeMap<String, String>) -> Response {
        let given = |name: &str| query.get(name).map(String::as_str).unwrap_or_default();
        let after = (given("key-marker"), given("upload-id-marker"));
        let held = self.held();
        let mut all: Vec<_> = held
            .unfinished
            .iter()
            .map(|(id, upload)| (upload.key.as_str(), id.as_str(), &upload.initiated))
            .filter(|(key, id, _)| key.starts_with(given("prefix")) && (*key, *id) > after)
            .collect();
        all.sort_unstable();
        let is_cut = all.len() > PAGE;
        all.truncate(PAGE);
        let mut page = format!("<Result><IsTruncated>{is_cut}</IsTruncated>");
        if let Some((key, id, _)) = all.last().filter(|_| is_cut) {
            page.push_str(&format!(
                "<NextKeyMarker>{}</NextKeyMarker><NextUploadIdMarker>{}</NextUploadIdMarker>",
                escaped(key),
                escaped(id)
            ));
        }
        for (key, id, initiated) in all {
            page.push_str(&format!(
                "<Upload><Key>{}</Key><UploadId>{}</UploadId><Initiated>{initiated}</Initiated></Upload>",
                escaped(key),
                escaped(id)
            ));
        }
        (page + "</Result>").into_response()
    }

    fn read(&self, key: &str, range: Option<&axum::http::HeaderValue>) -> Response {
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
            Some(part) => (StatusCode::PARTIAL_CONTENT, part.to_vec()).into_response(),
            None => StatusCode::RANGE_NOT_SATISFIABLE.into_response(),
        }
    }
}

pub async fn serve(router: Router) -> std::io::Result<String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{address}"))
}

fn tag(body: &[u8]) -> String {
    format!("\"{}\"", blake3::hash(body))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
