use axum::http::{HeaderMap, header};

pub(crate) const COOKIE: &str = "acloud.locale";
pub(crate) const SECURED_COOKIE: &str = "__Host-acloud.locale";
const SUPPORTED: [&str; 2] = ["en", "de"];

pub(crate) fn preferred(headers: &HeaderMap, fallback: &str) -> String {
    chosen(&sent(headers))
        .or_else(|| browser(headers))
        .unwrap_or(fallback)
        .to_owned()
}

pub(crate) fn chosen(cookies: &[&str]) -> Option<&'static str> {
    let pairs = cookies.iter().flat_map(|value| value.split(';'));
    [SECURED_COOKIE, COOKIE].into_iter().find_map(|name| {
        pairs
            .clone()
            .find_map(|pair| pair.trim().strip_prefix(name)?.strip_prefix('='))
            .and_then(|wanted| SUPPORTED.into_iter().find(|known| *known == wanted))
    })
}

fn sent(headers: &HeaderMap) -> Vec<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect()
}

fn browser(headers: &HeaderMap) -> Option<&'static str> {
    let first = headers.get(header::ACCEPT_LANGUAGE)?.to_str().ok()?;
    let is_german = first.trim().to_ascii_lowercase().starts_with("de");
    Some(if is_german { "de" } else { "en" })
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, header};

    use super::preferred;

    fn headers(cookie: &'static str, accepted: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, HeaderValue::from_static(cookie));
        headers.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static(accepted));
        headers
    }

    #[test]
    fn the_own_choice_beats_the_browser_and_the_browser_beats_the_instance() {
        let both = headers("a=1; acloud.locale=de", "en-GB,en;q=0.9");
        assert_eq!(preferred(&both, "en"), "de");
        let secured = headers("__Host-acloud.locale=de", "en-GB");
        assert_eq!(preferred(&secured, "en"), "de");
        let left_over = headers("acloud.locale=en; __Host-acloud.locale=de", "en-GB");
        assert_eq!(preferred(&left_over, "en"), "de");
        assert_eq!(preferred(&headers("a=1", "de-DE,de;q=0.9"), "en"), "de");
        assert_eq!(preferred(&headers("acloud.locale=xx", "fr"), "de"), "en");
        assert_eq!(preferred(&HeaderMap::new(), "de"), "de");
    }
}
