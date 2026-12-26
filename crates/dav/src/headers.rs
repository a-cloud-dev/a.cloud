use acloud_files::Entry;
use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::Response;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

pub(crate) const OC_ETAG: HeaderName = HeaderName::from_static("oc-etag");
pub(crate) const OC_FILEID: HeaderName = HeaderName::from_static("oc-fileid");
pub(crate) const OC_MTIME: HeaderName = HeaderName::from_static("x-oc-mtime");

const FILENAME_STAR: AsciiSet = NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub(crate) fn value(text: &str) -> HeaderValue {
    HeaderValue::from_str(text).unwrap_or_else(|_| HeaderValue::from_static(""))
}

pub(crate) fn quoted(etag: &str) -> String {
    format!("\"{etag}\"")
}

pub(crate) fn file_id(node_id: i64, instance: &str) -> String {
    format!("{node_id:08}{instance}")
}

pub(crate) fn plain(status: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = status;
    response
}

pub(crate) fn add_entry_headers(headers: &mut HeaderMap, entry: &Entry, instance: &str) {
    let etag = value(&quoted(&entry.node.etag));
    headers.insert(axum::http::header::ETAG, etag.clone());
    headers.insert(OC_ETAG, etag);
    headers.insert(OC_FILEID, value(&file_id(entry.node.id, instance)));
}

pub(crate) fn with_entry(status: StatusCode, entry: &Entry, instance: &str) -> Response {
    let mut response = plain(status);
    add_entry_headers(response.headers_mut(), entry, instance);
    response
}

pub(crate) fn content_disposition(name: &str) -> String {
    let encoded = utf8_percent_encode(name, &FILENAME_STAR);
    format!("attachment; filename*=UTF-8''{encoded}; filename=\"{encoded}\"")
}

pub(crate) fn add_download_security(headers: &mut HeaderMap) {
    headers.insert(
        axum::http::header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none';"),
    );
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        axum::http::header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        HeaderName::from_static("x-permitted-cross-domain-policies"),
        HeaderValue::from_static("none"),
    );
    headers.insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    headers.insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_ids_are_padded_and_suffixed() {
        assert_eq!(file_id(42, "ocabc"), "00000042ocabc");
        assert_eq!(file_id(123_456_789, "ocabc"), "123456789ocabc");
    }

    #[test]
    fn disposition_matches_upstream_shape() {
        assert_eq!(
            content_disposition("welcome.txt"),
            "attachment; filename*=UTF-8''welcome.txt; filename=\"welcome.txt\""
        );
        let header = content_disposition("Ünï \"x\".txt");
        assert!(header.contains("filename*=UTF-8''%C3%9Cn%C3%AF%20%22x%22.txt;"));
        assert!(HeaderValue::from_str(&header).is_ok());
    }
}
