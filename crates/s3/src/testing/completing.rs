use axum::body::Bytes;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use super::{Bucket, Flaw, Unfinished, tag};

#[derive(Deserialize)]
struct Listed {
    #[serde(rename = "Part", default)]
    parts: Vec<ListedPart>,
}

#[derive(Deserialize)]
struct ListedPart {
    #[serde(rename = "PartNumber")]
    number: u32,
    #[serde(rename = "ETag")]
    tag: String,
}

impl Bucket {
    pub(super) fn complete(&self, id: &str, listed: &[u8]) -> Response {
        if self.flaw == Flaw::EmptyCompletion {
            return StatusCode::OK.into_response();
        }
        let mut held = self.held();
        let Some(upload) = held.unfinished.get(id) else {
            let error = "<Error><Code>NoSuchUpload</Code></Error>";
            return (StatusCode::NOT_FOUND, error).into_response();
        };
        if self.flaw == Flaw::CompletionFails || !self.is_complete(upload, listed) {
            return "<?xml version=\"1.0\"?><Error><Code>InternalError</Code></Error>"
                .into_response();
        }
        if let Some(upload) = held.unfinished.remove(id) {
            let parts: Vec<Bytes> = upload.parts.into_values().collect();
            let mut object = parts.concat();
            if self.flaw == Flaw::ShortObjects {
                object.pop();
            }
            held.objects.insert(upload.key, object);
        }
        if self.flaw == Flaw::CompletionAnswerIsLost {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        "<CompleteMultipartUploadResult/>".into_response()
    }

    fn is_complete(&self, upload: &Unfinished, listed: &[u8]) -> bool {
        let Ok(listed) = quick_xml::de::from_reader::<_, Listed>(listed) else {
            return false;
        };
        let is_listed = listed
            .parts
            .iter()
            .map(|part| (part.number, part.tag.clone()))
            .eq(upload
                .parts
                .iter()
                .map(|(number, body)| (*number, tag(body))));
        let mut before_the_last = upload.parts.values().rev().skip(1);
        is_listed && before_the_last.all(|body| body.len() >= self.smallest_part)
    }
}
