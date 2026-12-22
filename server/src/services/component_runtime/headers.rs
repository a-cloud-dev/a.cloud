use laravel::http::{HeaderMap, HeaderValue, header::HeaderName};

const PRIVATE_PREFIX: &str = "x-plugin-";
const MAX_HEADERS: usize = 64;
const FORWARDED: [&str; 10] = [
    "accept",
    "accept-language",
    "content-language",
    "content-type",
    "if-match",
    "if-modified-since",
    "if-none-match",
    "if-unmodified-since",
    "range",
    "user-agent",
];
const RETURNED: [&str; 8] = [
    "accept-ranges",
    "content-disposition",
    "content-language",
    "content-range",
    "content-type",
    "etag",
    "last-modified",
    "location",
];
const ENFORCED: [(&str, &str); 3] = [
    (
        "content-security-policy",
        "default-src 'none'; sandbox; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
    ),
    ("x-content-type-options", "nosniff"),
    ("cache-control", "private, no-store"),
];

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the plugin response is not allowed")]
pub(crate) struct RefusedResponse;

pub(crate) fn forwarded_headers(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .filter(|(name, _)| is_listed(name.as_str(), &FORWARDED))
        .filter_map(|(name, value)| {
            let value = value.to_str().ok()?;
            Some((name.as_str().to_owned(), value.to_owned()))
        })
        .take(MAX_HEADERS)
        .collect()
}

pub(crate) fn response_headers(
    plugin: &str,
    status: u16,
    headers: Vec<(String, String)>,
) -> Result<HeaderMap, RefusedResponse> {
    if !(200..=599).contains(&status) || headers.len() > MAX_HEADERS {
        return Err(RefusedResponse);
    }
    let mut allowed = HeaderMap::new();
    for (name, value) in headers {
        let name = name.to_ascii_lowercase();
        if !is_listed(&name, &RETURNED) {
            continue;
        }
        if name == "location" && !is_own_path(plugin, &value) {
            return Err(RefusedResponse);
        }
        let name = HeaderName::try_from(name).map_err(|_| RefusedResponse)?;
        let value = HeaderValue::try_from(value).map_err(|_| RefusedResponse)?;
        allowed.append(name, value);
    }
    for (name, value) in ENFORCED {
        allowed.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    Ok(allowed)
}

fn is_listed(name: &str, list: &[&str]) -> bool {
    list.contains(&name) || name.starts_with(PRIVATE_PREFIX)
}

fn is_own_path(plugin: &str, location: &str) -> bool {
    let path = location.split(['?', '#']).next().unwrap_or_default();
    let lower = path.to_ascii_lowercase();
    path.strip_prefix(&format!("/plugins/{plugin}/api"))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        && !path.contains('\\')
        && !location.chars().any(char::is_control)
        && !lower.contains("%2e")
        && !lower.contains("%2f")
        && !lower.contains("%5c")
        && !path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(entries: &[(&str, &str)]) -> Vec<(String, String)> {
        entries
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn credentials_never_reach_a_plugin() {
        let mut headers = HeaderMap::new();
        for name in [
            "cookie",
            "authorization",
            "proxy-authorization",
            "x-csrf-token",
            "x-xsrf-token",
            "x-forwarded-for",
            "connection",
            "accept",
            "x-plugin-note",
        ] {
            headers.insert(
                HeaderName::try_from(name).unwrap_or(HeaderName::from_static("accept")),
                HeaderValue::from_static("value"),
            );
        }
        let mut names: Vec<String> = forwarded_headers(&headers)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        names.sort();
        assert_eq!(names, ["accept", "x-plugin-note"]);
    }

    #[test]
    fn a_plugin_cannot_set_cookies_or_weaken_the_policy() {
        let headers = response_headers(
            "notes",
            200,
            pairs(&[
                ("set-cookie", "session=stolen"),
                ("Content-Security-Policy", "default-src *"),
                ("strict-transport-security", "max-age=0"),
                ("transfer-encoding", "chunked"),
                ("cache-control", "public"),
                ("content-type", "text/html"),
            ]),
        )
        .unwrap_or_default();
        assert!(!headers.contains_key("set-cookie"));
        assert!(!headers.contains_key("transfer-encoding"));
        assert!(!headers.contains_key("strict-transport-security"));
        assert_eq!(headers["content-type"], "text/html");
        assert_eq!(headers["cache-control"], "private, no-store");
        assert!(
            headers["content-security-policy"]
                .to_str()
                .is_ok_and(|policy| policy.contains("sandbox"))
        );
    }

    #[test]
    fn redirects_stay_inside_the_plugin() {
        let accepts = |location: &str| {
            response_headers("notes", 302, pairs(&[("location", location)])).is_ok()
        };
        assert!(accepts("/plugins/notes/api/items?page=2"));
        for location in [
            "https://elsewhere.example/",
            "//elsewhere.example/",
            "/admin/users",
            "/plugins/notes/apix",
            "/plugins/other/api",
            "/plugins/notes/api/../../admin",
            "/plugins/notes/api/%2e%2e/admin",
            "/plugins/notes/api\\..\\admin",
            "items",
        ] {
            assert!(!accepts(location), "{location}");
        }
    }

    #[test]
    fn informational_statuses_are_refused() {
        assert_eq!(
            response_headers("notes", 101, Vec::new()),
            Err(RefusedResponse)
        );
    }
}
