use acloud_core::users::User;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::error::DavError;

const DAV_ROOT: &str = "/remote.php/dav";
const LEGACY_ROOT: &str = "/remote.php/webdav";
const MAX_SEGMENT_BYTES: usize = 1024;
const MAX_SEGMENTS: usize = 128;

const SEGMENT: AsciiSet = NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Area {
    Root,
    Principals,
    Files,
    Uploads,
    Trash,
    AddressBooks,
}

#[derive(Clone, Debug)]
pub(crate) struct Route {
    pub area: Area,
    pub user: Option<String>,
    pub segments: Vec<String>,
    pub base: String,
}

pub(crate) fn encode_segment(out: &mut String, segment: &str) {
    for piece in utf8_percent_encode(segment, &SEGMENT) {
        out.push_str(piece);
    }
}

pub(crate) fn encode_path(base: &str, segments: &[String]) -> String {
    let mut out = String::with_capacity(base.len() + segments.len() * 24);
    out.push_str(base);
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            out.push('/');
        }
        encode_segment(&mut out, segment);
    }
    out
}

fn after_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(prefix)?;
    if rest.is_empty() {
        return Some("");
    }
    rest.strip_prefix('/')
}

fn bad_path(message: &str) -> DavError {
    DavError::bad_request(message.to_owned())
}

fn decode_segment(raw: &str) -> Result<String, DavError> {
    if raw.is_empty() {
        return Err(bad_path("Empty path segment"));
    }
    if raw.len() > MAX_SEGMENT_BYTES {
        return Err(bad_path("Path segment too long"));
    }
    let decoded = percent_decode_str(raw)
        .decode_utf8()
        .map_err(|_| bad_path("Path is not valid UTF-8"))?;
    if decoded == "." || decoded == ".." {
        return Err(bad_path("Relative path segments are not allowed"));
    }
    if decoded.contains(['/', '\\']) || decoded.chars().any(char::is_control) {
        return Err(bad_path("Path segment contains forbidden characters"));
    }
    Ok(decoded.into_owned())
}

fn decode_segments(rest: &str) -> Result<Vec<String>, DavError> {
    if rest.is_empty() {
        return Ok(Vec::new());
    }
    let trimmed = rest.strip_suffix('/').unwrap_or(rest);
    let segments = trimmed
        .split('/')
        .map(decode_segment)
        .collect::<Result<Vec<_>, _>>()?;
    if segments.len() > MAX_SEGMENTS {
        return Err(bad_path("Path too deep"));
    }
    Ok(segments)
}

fn user_base(kind: &str, user: &str) -> String {
    let mut base = format!("{DAV_ROOT}/{kind}/");
    encode_segment(&mut base, user);
    base.push('/');
    base
}

impl Route {
    pub(crate) fn parse(path: &str) -> Result<Self, DavError> {
        if let Some(rest) = after_prefix(path, LEGACY_ROOT) {
            return Ok(Self {
                area: Area::Files,
                user: None,
                segments: decode_segments(rest)?,
                base: format!("{LEGACY_ROOT}/"),
            });
        }
        let rest = after_prefix(path, DAV_ROOT).ok_or_else(DavError::not_found)?;
        let mut segments = decode_segments(rest)?.into_iter();
        let Some(kind) = segments.next() else {
            return Ok(Self {
                area: Area::Root,
                user: None,
                segments: Vec::new(),
                base: format!("{DAV_ROOT}/"),
            });
        };
        let area = match kind.as_str() {
            "principals" => Area::Principals,
            "files" => Area::Files,
            "uploads" => Area::Uploads,
            "trashbin" => Area::Trash,
            "addressbooks" => Area::AddressBooks,
            _ => return Err(DavError::not_found()),
        };
        Self::user_scoped(area, &kind, segments.collect())
    }

    fn user_scoped(area: Area, kind: &str, mut rest: Vec<String>) -> Result<Self, DavError> {
        if area == Area::Principals {
            if rest.first().map(String::as_str) != Some("users") || rest.len() != 2 {
                return Err(DavError::not_found());
            }
            rest.remove(0);
        }
        if area == Area::AddressBooks {
            if rest.first().map(String::as_str) != Some("users") {
                return Err(DavError::not_found());
            }
            rest.remove(0);
        }
        if rest.is_empty() {
            return Err(DavError::not_found());
        }
        let user = rest.remove(0);
        let base = if area == Area::Principals {
            user_base("principals/users", &user)
        } else if area == Area::AddressBooks {
            user_base("addressbooks/users", &user)
        } else {
            user_base(kind, &user)
        };
        Ok(Self {
            area,
            user: Some(user),
            segments: rest,
            base,
        })
    }

    pub(crate) fn is_owned_by(&self, user: &User) -> bool {
        self.user
            .as_deref()
            .is_none_or(|name| name.eq_ignore_ascii_case(&user.username))
    }

    pub(crate) fn href(&self) -> String {
        let mut href = encode_path(&self.base, &self.segments);
        if !self.segments.is_empty() {
            href.push('/');
        }
        href
    }

    pub(crate) fn parent_prefix(&self) -> String {
        let keep = self.segments.len().saturating_sub(1);
        let mut prefix = encode_path(&self.base, &self.segments[..keep]);
        if keep > 0 {
            prefix.push('/');
        }
        prefix
    }
}

pub(crate) fn parse_destination(value: &str, host: Option<&str>) -> Result<Route, DavError> {
    let path = match value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    {
        Some(rest) => {
            let start = rest
                .find('/')
                .ok_or_else(|| DavError::bad_request("Destination has no path"))?;
            let host = host.ok_or_else(|| DavError::bad_request("Missing Host header"))?;
            if !rest[..start].eq_ignore_ascii_case(host) {
                return Err(DavError::bad_gateway("Destination is on another server"));
            }
            &rest[start..]
        }
        None if value.starts_with('/') => value,
        None => return Err(DavError::bad_request("Destination is not an absolute URI")),
    };
    if path.contains(['?', '#']) {
        return Err(DavError::bad_request("Destination must not carry a query"));
    }
    Route::parse(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(path: &str) -> Route {
        Route::parse(path).unwrap()
    }

    #[test]
    fn parses_files_paths_and_decodes_once() {
        let route = parse("/remote.php/dav/files/alice/Photos/a%20b%2520.txt");
        assert_eq!(route.area, Area::Files);
        assert_eq!(route.user.as_deref(), Some("alice"));
        assert_eq!(route.segments, ["Photos", "a b%20.txt"]);
        assert_eq!(route.base, "/remote.php/dav/files/alice/");
    }

    #[test]
    fn trailing_slash_is_ignored_and_root_is_empty() {
        assert!(parse("/remote.php/dav/files/alice/").segments.is_empty());
        assert!(parse("/remote.php/dav/files/alice").segments.is_empty());
        assert_eq!(parse("/remote.php/dav/files/alice/a/").segments, ["a"]);
    }

    #[test]
    fn legacy_alias_has_no_user() {
        let route = parse("/remote.php/webdav/docs/x");
        assert_eq!(route.area, Area::Files);
        assert!(route.user.is_none());
        assert_eq!(route.segments, ["docs", "x"]);
        assert_eq!(route.base, "/remote.php/webdav/");
    }

    #[test]
    fn other_areas() {
        assert_eq!(parse("/remote.php/dav/").area, Area::Root);
        assert_eq!(parse("/remote.php/dav").area, Area::Root);
        let principal = parse("/remote.php/dav/principals/users/bob/");
        assert_eq!(principal.area, Area::Principals);
        assert_eq!(principal.user.as_deref(), Some("bob"));
        let upload = parse("/remote.php/dav/uploads/bob/abc/00001");
        assert_eq!(upload.area, Area::Uploads);
        assert_eq!(upload.segments, ["abc", "00001"]);
        let trash = parse("/remote.php/dav/trashbin/bob/trash/x.d1");
        assert_eq!(trash.area, Area::Trash);
        assert_eq!(trash.segments, ["trash", "x.d1"]);
    }

    #[test]
    fn address_book_paths_follow_nextcloud() {
        let book = parse("/remote.php/dav/addressbooks/users/bob/contacts/");
        assert_eq!(book.area, Area::AddressBooks);
        assert_eq!(book.segments, ["contacts"]);
        assert_eq!(book.base, "/remote.php/dav/addressbooks/users/bob/");
        assert!(Route::parse("/remote.php/dav/addressbooks/bob/contacts").is_err());
        assert!(Route::parse("/remote.php/dav/calendars/bob/").is_err());
    }

    #[test]
    fn rejects_traversal_and_odd_segments() {
        for path in [
            "/remote.php/dav/files/alice/../bob/x",
            "/remote.php/dav/files/alice/%2e%2e/x",
            "/remote.php/dav/files/alice/./x",
            "/remote.php/dav/files/alice/a//b",
            "/remote.php/dav/files/alice/a%2Fb",
            "/remote.php/dav/files/alice/a%00b",
            "/remote.php/dav/files/alice/a%0ab",
            "/remote.php/dav/files/alice/a%5Cb",
            "/remote.php/dav/files/alice/%ff",
            "/remote.php/dav/files/alice//",
            "/remote.php/webdav/a/../b",
        ] {
            assert!(Route::parse(path).is_err(), "{path} should be rejected");
        }
    }

    #[test]
    fn unknown_collections_are_not_found() {
        for path in [
            "/remote.php/dav/files",
            "/remote.php/dav/principals/users",
            "/remote.php/dav/principals/groups/x",
            "/remote.php/davx/files/alice",
            "/other",
        ] {
            assert!(Route::parse(path).is_err(), "{path}");
        }
    }

    #[test]
    fn encodes_hrefs_per_segment() {
        let route = parse("/remote.php/dav/files/al%20ice/Ünï/a%20b");
        assert_eq!(route.base, "/remote.php/dav/files/al%20ice/");
        assert_eq!(
            route.href(),
            "/remote.php/dav/files/al%20ice/%C3%9Cn%C3%AF/a%20b/"
        );
        assert_eq!(
            route.parent_prefix(),
            "/remote.php/dav/files/al%20ice/%C3%9Cn%C3%AF/"
        );
    }

    #[test]
    fn destination_accepts_paths_and_matching_hosts_only() {
        let route = parse_destination("/remote.php/dav/files/alice/x", Some("h")).unwrap();
        assert_eq!(route.segments, ["x"]);
        let route = parse_destination(
            "https://Cloud.test/remote.php/dav/files/alice/y%20z",
            Some("cloud.test"),
        )
        .unwrap();
        assert_eq!(route.segments, ["y z"]);
        assert!(
            parse_destination(
                "https://evil.test/remote.php/dav/files/alice/x",
                Some("cloud.test")
            )
            .is_err()
        );
        assert!(parse_destination("remote.php/dav/files/alice/x", Some("h")).is_err());
        assert!(parse_destination("/remote.php/dav/files/alice/x?y=1", Some("h")).is_err());
        assert!(parse_destination("/remote.php/dav/files/alice/../x", Some("h")).is_err());
    }
}
