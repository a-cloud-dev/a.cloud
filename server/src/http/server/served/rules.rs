use acloud_plugins::served::{covers, normalise};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};

const FORWARDED: [&str; 16] = [
    "accept",
    "accept-language",
    "brief",
    "content-language",
    "content-type",
    "depth",
    "if",
    "if-match",
    "if-none-match",
    "if-schedule-tag-match",
    "lock-token",
    "overwrite",
    "prefer",
    "schedule-reply",
    "timeout",
    "user-agent",
];

const ANSWERED: [&str; 12] = [
    "allow",
    "content-disposition",
    "content-language",
    "content-type",
    "dav",
    "etag",
    "last-modified",
    "ms-author-via",
    "preference-applied",
    "retry-after",
    "schedule-tag",
    "sync-token",
];

const PLAIN_DESTINATIONS: [&str; 3] = ["document", "empty", "image"];
const OCTETS: &str = "application/octet-stream";

pub(super) const LOCKED_DOWN: [(&str, &str); 4] = [
    ("content-security-policy", "sandbox; default-src 'none'"),
    ("x-content-type-options", "nosniff"),
    ("cross-origin-resource-policy", "same-origin"),
    ("cache-control", "private, no-store"),
];

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

pub(super) fn asked_by_a_browser_on_its_own(headers: &HeaderMap) -> bool {
    let is_worker = headers.contains_key("service-worker");
    let is_loaded =
        text(headers, "sec-fetch-dest").is_some_and(|dest| !PLAIN_DESTINATIONS.contains(&dest));
    let is_foreign = text(headers, "sec-fetch-site")
        .is_some_and(|site| site == "cross-site" || site == "same-site");
    is_worker || is_loaded || is_foreign
}

pub(super) fn forwarded(headers: &HeaderMap) -> Vec<(String, String)> {
    FORWARDED
        .iter()
        .flat_map(|name| {
            headers
                .get_all(*name)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .map(|value| ((*name).to_owned(), value.to_owned()))
        })
        .collect()
}

fn authority_of(destination: &str) -> (Option<&str>, &str) {
    let Some((_, rest)) = destination.split_once("://") else {
        return (None, destination);
    };
    match rest.find('/') {
        Some(at) => (Some(&rest[..at]), &rest[at..]),
        None => (Some(rest), "/"),
    }
}

pub(super) fn destination(
    headers: &HeaderMap,
    claim: &str,
) -> Result<Option<(String, String)>, StatusCode> {
    let Some(value) = headers.get("destination") else {
        return Ok(None);
    };
    let value = value.to_str().map_err(|_| StatusCode::BAD_REQUEST)?;
    let (authority, path) = authority_of(value);
    let host = text(headers, header::HOST.as_str());
    if authority.is_some_and(|named| !host.is_some_and(|own| own.eq_ignore_ascii_case(named))) {
        return Err(StatusCode::FORBIDDEN);
    }
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let read = normalise(path)
        .filter(|read| covers(claim, read))
        .ok_or(StatusCode::FORBIDDEN)?;
    Ok(Some(("destination".to_owned(), with_slash(read, path))))
}

pub(super) fn with_slash(read: String, raw: &str) -> String {
    if raw.ends_with('/') {
        format!("{read}/")
    } else {
        read
    }
}

fn is_script(media_type: &str) -> bool {
    let essence = media_type.split(';').next().unwrap_or_default();
    let essence = essence.trim().to_ascii_lowercase();
    let is_code = [
        "javascript",
        "ecmascript",
        "jscript",
        "livescript",
        "text/css",
    ]
    .iter()
    .any(|word| essence.contains(word));
    is_code || media_type.contains(',')
}

pub(super) fn answered(headers: Vec<(String, String)>) -> Vec<(HeaderName, HeaderValue)> {
    headers
        .into_iter()
        .filter_map(|(name, value)| {
            let name = name.to_ascii_lowercase();
            if !ANSWERED.contains(&name.as_str()) {
                return None;
            }
            let value = if name == "content-type" && is_script(&value) {
                OCTETS.to_owned()
            } else {
                value
            };
            Some((
                HeaderName::try_from(name).ok()?,
                HeaderValue::try_from(value).ok()?,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| {
                let value = HeaderValue::from_str(value).expect("header value");
                (HeaderName::from_static(name), value)
            })
            .collect()
    }

    #[test]
    fn secrets_never_reach_the_app() {
        let sent = headers(&[
            ("authorization", "Basic x"),
            ("cookie", "session=1"),
            ("x-csrf-token", "t"),
            ("depth", "1"),
        ]);

        assert_eq!(forwarded(&sent), [("depth".to_owned(), "1".to_owned())]);
    }

    #[test]
    fn an_app_cannot_set_what_reaches_beyond_its_answer() {
        let sent = [
            "set-cookie",
            "service-worker-allowed",
            "clear-site-data",
            "access-control-allow-origin",
            "strict-transport-security",
            "content-security-policy",
            "refresh",
            "connection",
            "transfer-encoding",
            "content-length",
            "location",
            "link",
            "cache-control",
        ]
        .map(|name| (name.to_owned(), "x".to_owned()));

        assert!(answered(sent.to_vec()).is_empty());
    }

    #[test]
    fn script_is_answered_as_octets() {
        for kind in [
            "text/javascript",
            "Application/JavaScript; charset=utf-8",
            "text/ecmascript",
            "text/css",
            "text/plain;a=b, text/javascript",
        ] {
            let kept = answered(vec![("Content-Type".to_owned(), kind.to_owned())]);
            assert_eq!(kept[0].1, OCTETS, "{kind}");
        }
    }

    #[test]
    fn a_page_cannot_load_an_answer_as_code() {
        assert!(asked_by_a_browser_on_its_own(&headers(&[(
            "service-worker",
            "script"
        )])));
        for dest in ["script", "worker", "style", "iframe", "serviceworker"] {
            let sent = headers(&[("sec-fetch-dest", dest)]);
            assert!(asked_by_a_browser_on_its_own(&sent), "{dest}");
        }
        let foreign = headers(&[("sec-fetch-site", "cross-site")]);
        assert!(asked_by_a_browser_on_its_own(&foreign));
        assert!(!asked_by_a_browser_on_its_own(&headers(&[("depth", "1")])));
    }

    #[test]
    fn a_destination_stays_on_this_server_and_inside_the_claim() {
        let read = |value: &str| {
            let sent = headers(&[("host", "cloud.test"), ("destination", value)]);
            destination(&sent, "/notes")
        };
        for fine in ["/notes/a%20b", "https://cloud.test/notes/a%20b"] {
            let (_, path) = read(fine).expect(fine).expect("sent");
            assert_eq!(path, "/notes/a b", "{fine}");
        }
        for refused in [
            "https://evil.test/notes/a",
            "https://cloud.test.evil.test/notes/a",
            "/notes/%2e%2e/login",
            "/other/a",
            "/notesx",
            "//evil.test/notes",
        ] {
            assert_eq!(read(refused), Err(StatusCode::FORBIDDEN), "{refused}");
        }
    }
}
