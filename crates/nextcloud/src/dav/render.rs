use acloud_files::Usage;
use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::response::Response;

use crate::dav::error::DavError;
use crate::dav::locks::LockView;
use crate::dav::props::{Column, Known};

const PREAMBLE: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:multistatus xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\" xmlns:oc=\"http://owncloud.org/ns\" xmlns:nc=\"http://nextcloud.org/ns\" xmlns:ocs=\"http://open-collaboration-services.org/ns\">";
const FOUND_END: &str = "</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>";
const MISSING_END: &str = "</d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>";
const ROW_OVERHEAD: usize = 160;
const PROP_ESTIMATE: usize = 72;
const MAX_FIRST_RESERVE: usize = 16 * 1024 * 1024;
const MAX_ANSWER: usize = 128 * 1024 * 1024;
const PREFERENCE_APPLIED: HeaderName = HeaderName::from_static("preference-applied");

pub(crate) struct Ctx<'a> {
    pub instance: &'a str,
    pub usage: Option<Usage>,
    pub locks: &'a [LockView],
}

impl<'a> Ctx<'a> {
    pub(crate) const fn new(instance: &'a str, usage: Option<Usage>) -> Self {
        Self {
            instance,
            usage,
            locks: &[],
        }
    }

    pub(crate) const fn with_locks(mut self, locks: &'a [LockView]) -> Self {
        self.locks = locks;
        self
    }
}

pub(crate) trait Resource {
    fn write_href(&self, out: &mut String);
    fn write_prop(&self, prop: Known, ctx: &Ctx<'_>, out: &mut String) -> bool;

    fn write_dead(&self, _namespace: &str, _name: &str, _out: &mut String) -> bool {
        false
    }

    fn write_all_dead(&self, _out: &mut String, _names_only: bool) {}
}

pub(crate) struct Multistatus<'a> {
    out: String,
    limit: usize,
    columns: &'a [Column],
    ctx: Ctx<'a>,
    names_only: bool,
    minimal: bool,
    hide_missing: bool,
    lists_dead: bool,
    missing: Vec<usize>,
}

impl<'a> Multistatus<'a> {
    pub(crate) fn new(
        columns: &'a [Column],
        ctx: Ctx<'a>,
        expected_rows: usize,
        minimal: bool,
        names_only: bool,
    ) -> Self {
        let expected =
            PREAMBLE.len() + 32 + expected_rows * (ROW_OVERHEAD + columns.len() * PROP_ESTIMATE);
        let mut out = String::with_capacity(expected.min(MAX_FIRST_RESERVE));
        out.push_str(PREAMBLE);
        Self {
            out,
            limit: MAX_ANSWER,
            columns,
            ctx,
            names_only,
            minimal,
            hide_missing: minimal || names_only,
            lists_dead: false,
            missing: Vec::with_capacity(columns.len()),
        }
    }

    pub(crate) fn hiding_missing(mut self) -> Self {
        self.hide_missing = true;
        self
    }

    pub(crate) fn listing_dead(mut self) -> Self {
        self.lists_dead = true;
        self
    }

    pub(crate) fn push<R: Resource>(&mut self, resource: &R) {
        if self.out.len() > self.limit {
            return;
        }
        self.out.push_str("<d:response><d:href>");
        resource.write_href(&mut self.out);
        self.out.push_str("</d:href>");
        self.write_found(resource);
        self.write_missing();
        self.out.push_str("</d:response>");
    }

    fn write_found<R: Resource>(&mut self, resource: &R) {
        self.missing.clear();
        let section_start = self.out.len();
        self.out.push_str("<d:propstat><d:prop>");
        let body_start = self.out.len();
        for (index, column) in self.columns.iter().enumerate() {
            let mark = self.out.len();
            let is_present = match (&column.known, &column.unknown) {
                (Some(known), _) => resource.write_prop(*known, &self.ctx, &mut self.out),
                (None, Some((namespace, name))) => {
                    resource.write_dead(namespace, name, &mut self.out)
                }
                (None, None) => false,
            };
            if !is_present {
                self.missing.push(index);
            } else if self.names_only {
                self.out.truncate(mark);
                self.out.push_str(&column.empty);
            }
        }
        if self.lists_dead {
            resource.write_all_dead(&mut self.out, self.names_only);
        }
        if self.out.len() == body_start {
            self.out.truncate(section_start);
        } else {
            self.out.push_str(FOUND_END);
        }
    }

    fn write_missing(&mut self) {
        if self.hide_missing || self.missing.is_empty() {
            return;
        }
        self.out.push_str("<d:propstat><d:prop>");
        for index in &self.missing {
            self.out.push_str(&self.columns[*index].empty);
        }
        self.out.push_str(MISSING_END);
    }

    pub(crate) fn finish(mut self) -> Result<Response, DavError> {
        if self.out.len() > self.limit {
            return Err(DavError::answer_too_large());
        }
        self.out.push_str("</d:multistatus>");
        let mut response = Response::new(Body::from(self.out));
        *response.status_mut() = StatusCode::MULTI_STATUS;
        let headers = response.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/xml; charset=utf-8"),
        );
        if self.minimal && !self.names_only {
            headers.insert(
                PREFERENCE_APPLIED,
                HeaderValue::from_static("return=minimal"),
            );
        }
        Ok(response)
    }
}

pub(crate) fn wants_minimal(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get_all("prefer")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|token| token.trim().eq_ignore_ascii_case("return=minimal"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dav::props::{Prop, columns};

    struct Fake;

    impl Resource for Fake {
        fn write_href(&self, out: &mut String) {
            out.push_str("/x/");
        }

        fn write_prop(&self, prop: Known, _: &Ctx<'_>, out: &mut String) -> bool {
            if prop == Known::ETag {
                out.push_str("<d:getetag>\"e\"</d:getetag>");
                true
            } else {
                false
            }
        }
    }

    fn body(minimal: bool, names_only: bool) -> String {
        let props = [
            Prop::from_name("DAV:", "getetag"),
            Prop::from_name("DAV:", "getcontentlength"),
            Prop::from_name("urn:custom", "thing"),
        ];
        let cols = columns(&props);
        let ctx = Ctx::new("oc", None);
        let mut multistatus = Multistatus::new(&cols, ctx, 1, minimal, names_only);
        multistatus.push(&Fake);
        let response = multistatus.finish().unwrap();
        let bytes = futures_util::FutureExt::now_or_never(axum::body::to_bytes(
            response.into_body(),
            1 << 20,
        ))
        .unwrap()
        .unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[test]
    fn an_answer_above_its_limit_stops_growing_and_is_refused() {
        let cols = columns(&[Prop::from_name("urn:custom", "thing")]);
        let mut multistatus = Multistatus::new(&cols, Ctx::new("oc", None), 1, false, false);
        multistatus.limit = 2000;
        for _ in 0..1000 {
            multistatus.push(&Fake);
        }
        assert!(multistatus.out.len() < 2500);
        assert_eq!(
            multistatus.finish().unwrap_err().status(),
            StatusCode::INSUFFICIENT_STORAGE
        );
    }

    #[test]
    fn splits_found_and_missing_props() {
        let xml = body(false, false);
        assert!(xml.contains("<d:propstat><d:prop><d:getetag>\"e\"</d:getetag></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>"));
        assert!(xml.contains("<d:getcontentlength/><thing xmlns=\"urn:custom\"/></d:prop><d:status>HTTP/1.1 404 Not Found"));
    }

    #[test]
    fn minimal_drops_the_404_section() {
        let xml = body(true, false);
        assert!(!xml.contains("404"));
        assert!(xml.contains("200 OK"));
    }

    #[test]
    fn propname_lists_supported_names_only() {
        let xml = body(false, true);
        assert!(xml.contains("<d:getetag/>"));
        assert!(!xml.contains("getcontentlength"));
    }

    #[test]
    fn minimal_is_read_from_prefer_header() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "prefer",
            HeaderValue::from_static("respond-async, return=minimal"),
        );
        assert!(wants_minimal(&headers));
        assert!(!wants_minimal(&axum::http::HeaderMap::new()));
    }
}
