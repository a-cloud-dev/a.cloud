use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use super::{Bucket, Flaw, NAME, tag};

pub(super) const SOURCE: &str = "x-amz-copy-source";

impl Bucket {
    pub(super) fn copy_part(&self, id: &str, number: u32, headers: &HeaderMap) -> Response {
        if number == 2 && self.flaw == Flaw::SecondCopyFails {
            return "<Error><Code>InternalError</Code></Error>".into_response();
        }
        let given = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
        let source = percent_encoding::percent_decode_str(given(SOURCE).unwrap_or_default())
            .decode_utf8_lossy();
        let key = source.trim_start_matches(&format!("{NAME}/"));
        let range = given("x-amz-copy-source-range")
            .and_then(|range| range.strip_prefix("bytes=")?.split_once('-'))
            .and_then(|(first, last)| Some(first.parse().ok()?..=last.parse::<usize>().ok()?));
        let mut held = self.held();
        held.copied += 1;
        let part = range
            .and_then(|range| held.objects.get(key)?.get(range))
            .map(Bytes::copy_from_slice);
        let part = part.map(|mut part| match self.flaw {
            Flaw::ShortCopies => part.split_to(part.len() - 1),
            _ => part,
        });
        let (Some(part), Some(upload)) = (part, held.unfinished.get_mut(id)) else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        let tag = tag(&part).replace('"', "&quot;");
        upload.parts.insert(number, part);
        format!("<CopyPartResult><ETag>{tag}</ETag></CopyPartResult>").into_response()
    }
}
