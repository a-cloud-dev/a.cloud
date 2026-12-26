use acloud_files::{Clash, Condition, Entry};
use axum::http::HeaderMap;
use axum::http::header::{IF_MATCH, IF_NONE_MATCH};

const IF: &str = "if";

use crate::dav::error::DavError;

pub(crate) fn unquote(tag: &str) -> &str {
    let tag = tag.trim();
    let tag = tag.strip_prefix("W/").unwrap_or(tag);
    tag.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(tag)
}

pub(crate) fn matches_any(header: &str, etag: &str) -> bool {
    header
        .split(',')
        .map(str::trim)
        .any(|candidate| candidate == "*" || unquote(candidate) == etag)
}

fn header(headers: &HeaderMap, name: axum::http::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn if_header_etags(value: &str) -> Option<String> {
    if value.contains("Not ") {
        return None;
    }
    let mut tags = Vec::new();
    let mut rest = value;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let end = after.find(']')?;
        tags.push(after[..end].trim().to_owned());
        rest = &after[end + 1..];
    }
    (!tags.is_empty()).then(|| tags.join(","))
}

fn wanted_etags(headers: &HeaderMap) -> Option<String> {
    header(headers, IF_MATCH).map(str::to_owned)
}

fn header_named<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

pub(crate) fn check_write(headers: &HeaderMap, existing: Option<&Entry>) -> Result<(), DavError> {
    if let Some(wanted) = wanted_etags(headers) {
        let holds = existing.is_some_and(|entry| matches_any(&wanted, &entry.node.etag));
        if !holds {
            return Err(DavError::precondition_failed(
                "The If-Match precondition failed",
            ));
        }
    }
    if let Some(unwanted) = header(headers, IF_NONE_MATCH) {
        let violated = existing.is_some_and(|entry| matches_any(unwanted, &entry.node.etag));
        if violated {
            return Err(DavError::precondition_failed(
                "The resource already exists or matches",
            ));
        }
    }
    Ok(())
}

pub(crate) fn needs_lookup(headers: &HeaderMap) -> bool {
    headers.contains_key(IF_MATCH)
        || headers.contains_key(IF_NONE_MATCH)
        || header_named(headers, IF).is_some_and(|value| value.contains('['))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Guard {
    None,
    MustNotExist,
    EtagIs(String),
}

impl Guard {
    pub(crate) const fn clash(&self) -> Clash {
        match self {
            Self::MustNotExist => Clash::Refuse,
            Self::None | Self::EtagIs(_) => Clash::Reuse,
        }
    }

    pub(crate) fn condition(&self) -> Condition<'_> {
        match self {
            Self::EtagIs(etag) => Condition::EtagIs(etag),
            Self::None | Self::MustNotExist => Condition::None,
        }
    }
}

pub(crate) fn write_guard(headers: &HeaderMap, is_overwrite_allowed: bool) -> Guard {
    if !is_overwrite_allowed
        || header(headers, IF_NONE_MATCH).is_some_and(|value| value.trim() == "*")
    {
        return Guard::MustNotExist;
    }
    let wanted =
        wanted_etags(headers).or_else(|| header_named(headers, IF).and_then(if_header_etags));
    match wanted {
        Some(value) if value.trim() != "*" && !value.contains(',') => {
            Guard::EtagIs(unquote(&value).to_owned())
        }
        _ => Guard::None,
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(pairs: &[(axum::http::HeaderName, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(name.clone(), HeaderValue::from_str(value).unwrap());
        }
        map
    }

    #[test]
    fn unquotes_strong_and_weak_tags() {
        assert_eq!(unquote("\"abc\""), "abc");
        assert_eq!(unquote("W/\"abc\""), "abc");
        assert_eq!(unquote(" abc "), "abc");
    }

    #[test]
    fn matches_lists_and_wildcards() {
        assert!(matches_any("\"a\", \"b\"", "b"));
        assert!(matches_any("*", "anything"));
        assert!(!matches_any("\"a\"", "b"));
    }

    #[test]
    fn conditions_from_headers() {
        let star = headers(&[(IF_NONE_MATCH, "*")]);
        assert_eq!(write_guard(&star, true), Guard::MustNotExist);
        let tagged = headers(&[(IF_MATCH, "\"abc\"")]);
        assert_eq!(write_guard(&tagged, true), Guard::EtagIs("abc".to_owned()));
        assert_eq!(write_guard(&HeaderMap::new(), true), Guard::None);
        assert_eq!(write_guard(&HeaderMap::new(), false), Guard::MustNotExist);
    }

    #[test]
    fn if_header_etags_act_like_if_match() {
        let tagged = headers(&[(
            axum::http::HeaderName::from_static("if"),
            "<https://h/x> ([\"abc\"])",
        )]);
        assert_eq!(write_guard(&tagged, true), Guard::EtagIs("abc".to_owned()));
        assert!(needs_lookup(&tagged));
        let lock = headers(&[(
            axum::http::HeaderName::from_static("if"),
            "(<opaquelocktoken:1234>)",
        )]);
        assert!(!needs_lookup(&lock));
        assert_eq!(write_guard(&lock, true), Guard::None);
        let negated = headers(&[(axum::http::HeaderName::from_static("if"), "(Not [\"abc\"])")]);
        assert!(needs_lookup(&negated));
        assert_eq!(write_guard(&negated, true), Guard::None);
    }

    #[test]
    fn missing_resource_fails_if_match_and_passes_if_none_match() {
        assert!(check_write(&headers(&[(IF_MATCH, "\"a\"")]), None).is_err());
        assert!(check_write(&headers(&[(IF_NONE_MATCH, "*")]), None).is_ok());
        assert!(check_write(&HeaderMap::new(), None).is_ok());
    }
}
