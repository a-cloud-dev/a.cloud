use acloud_files::blobs::Tap;
use axum::http::HeaderMap;
use sha1::{Digest as _, Sha1};

use crate::dav::error::DavError;

const MIN_MTIME: i64 = 24 * 60 * 60;
const MOD_ADLER: u32 = 65_521;
const ADLER_BLOCK: usize = 5552;

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn numeric(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.starts_with("0x") || raw.starts_with("0X") {
        return None;
    }
    if let Ok(whole) = raw.parse::<i64>() {
        return Some(whole);
    }
    let float = raw
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())?;
    Some(float.trunc() as i64)
}

pub(crate) fn sanitize_mtime(raw: &str) -> Result<i64, DavError> {
    let seconds = numeric(raw).ok_or_else(|| {
        DavError::bad_request(format!(
            "X-OC-MTime header must be a valid integer (unix timestamp), got \"{raw}\"."
        ))
    })?;
    if seconds <= MIN_MTIME {
        return Err(DavError::bad_request(format!(
            "X-OC-MTime header must be a valid positive unix timestamp greater than one day, got \"{raw}\"."
        )));
    }
    Ok(seconds)
}

pub(crate) fn request_mtime(headers: &HeaderMap) -> Result<Option<i64>, DavError> {
    text(headers, "x-oc-mtime").map(sanitize_mtime).transpose()
}

pub(crate) fn lenient_mtime(headers: &HeaderMap) -> Result<Option<i64>, DavError> {
    text(headers, "x-oc-mtime")
        .map(|raw| {
            numeric(raw).map(|seconds| seconds.max(0)).ok_or_else(|| {
                DavError::bad_request("X-OC-MTime header must be an integer (unix timestamp).")
            })
        })
        .transpose()
}

pub(crate) fn total_length(headers: &HeaderMap) -> Option<i64> {
    text(headers, "oc-total-length").and_then(|raw| raw.trim().parse().ok())
}

pub(crate) fn body_length(headers: &HeaderMap) -> Option<i64> {
    text(headers, "content-length").and_then(|length| length.trim().parse().ok())
}

pub(crate) fn declared_length(headers: &HeaderMap) -> i64 {
    [
        "oc-total-length",
        "x-expected-entity-length",
        "content-length",
    ]
    .iter()
    .filter_map(|name| text(headers, name))
    .filter_map(|raw| raw.trim().parse::<i64>().ok())
    .max()
    .unwrap_or(0)
}

pub(crate) fn checksum_header(headers: &HeaderMap) -> Option<String> {
    let (kind, hex) = text(headers, "oc-checksum")?.trim().split_once(':')?;
    let kind = kind.trim().to_ascii_uppercase();
    let hex = hex.trim().to_ascii_lowercase();
    let is_known = matches!(kind.as_str(), "SHA1" | "ADLER32");
    let is_hex = !hex.is_empty() && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    (is_known && is_hex).then(|| format!("{kind}:{hex}"))
}

pub(crate) fn auto_mkcol(headers: &HeaderMap) -> bool {
    ["x-nc-webdav-auto-mkcol", "x-nc-webdav-automkcol"]
        .iter()
        .any(|name| text(headers, name).is_some_and(|value| value.trim() == "1"))
}

pub(crate) enum Digest {
    Sha1(Box<Sha1>, String),
    Adler(u32, u32, String),
}

impl Digest {
    pub(crate) fn from_headers(headers: &HeaderMap) -> Option<Self> {
        let (kind, expected) =
            text(headers, "oc-checksum").and_then(|raw| raw.trim().split_once(':'))?;
        let expected = expected.trim().to_ascii_lowercase();
        match kind.trim().to_ascii_lowercase().as_str() {
            "sha1" => Some(Self::Sha1(Box::default(), expected)),
            "adler32" => Some(Self::Adler(1, 0, expected)),
            _ => None,
        }
    }

    pub(crate) fn verify(self) -> Result<(), DavError> {
        let (computed, expected) = match self {
            Self::Sha1(hasher, expected) => (format!("{:x}", hasher.finalize()), expected),
            Self::Adler(low, high, expected) => (format!("{:08x}", (high << 16) | low), expected),
        };
        if computed == expected {
            Ok(())
        } else {
            Err(DavError::bad_request(
                "The computed checksum does not match the one received from the client.",
            ))
        }
    }
}

impl Tap for Digest {
    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sha1(hasher, _) => hasher.update(bytes),
            Self::Adler(low, high, _) => {
                for block in bytes.chunks(ADLER_BLOCK) {
                    for byte in block {
                        *low += u32::from(*byte);
                        *high += *low;
                    }
                    *low %= MOD_ADLER;
                    *high %= MOD_ADLER;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn with(name: &'static str, value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(name, HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn strict_mtime_follows_upstream_rules() {
        assert_eq!(sanitize_mtime("1700000000").unwrap(), 1_700_000_000);
        assert_eq!(sanitize_mtime(" 1700000000.9 ").unwrap(), 1_700_000_000);
        for bad in ["abc", "0x10", "", "86400", "-5", "0"] {
            assert!(sanitize_mtime(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn lenient_mtime_accepts_any_number() {
        assert_eq!(lenient_mtime(&with("x-oc-mtime", "5")).unwrap(), Some(5));
        assert_eq!(lenient_mtime(&with("x-oc-mtime", "-5")).unwrap(), Some(0));
        assert!(lenient_mtime(&with("x-oc-mtime", "soon")).is_err());
        assert_eq!(lenient_mtime(&HeaderMap::new()).unwrap(), None);
    }

    #[test]
    fn declared_length_is_the_largest_hint() {
        let mut headers = with("content-length", "10");
        headers.insert("oc-total-length", HeaderValue::from_static("500"));
        assert_eq!(declared_length(&headers), 500);
        assert_eq!(total_length(&headers), Some(500));
        assert_eq!(declared_length(&HeaderMap::new()), 0);
    }

    #[test]
    fn auto_mkcol_accepts_both_spellings() {
        assert!(auto_mkcol(&with("x-nc-webdav-auto-mkcol", "1")));
        assert!(auto_mkcol(&with("x-nc-webdav-automkcol", "1")));
        assert!(!auto_mkcol(&with("x-nc-webdav-auto-mkcol", "0")));
    }

    #[test]
    fn checksum_header_keeps_only_known_well_formed_values() {
        assert_eq!(
            checksum_header(&with("oc-checksum", "sha1:ABCDEF12")),
            Some("SHA1:abcdef12".to_owned())
        );
        for ignored in [
            "SHA256:aa",
            "MD5:abcd",
            "SHA1:",
            "SHA1:xyz",
            "nonsense",
            "MD5",
        ] {
            assert_eq!(
                checksum_header(&with("oc-checksum", ignored)),
                None,
                "{ignored}"
            );
        }
    }

    #[test]
    fn sha1_and_adler_checksums_verify() {
        let mut sha = Digest::from_headers(&with(
            "oc-checksum",
            "SHA1:a9993e364706816aba3e25717850c26c9cd0d89d",
        ))
        .unwrap();
        sha.update(b"ab");
        sha.update(b"c");
        assert!(sha.verify().is_ok());
        let mut adler = Digest::from_headers(&with("oc-checksum", "ADLER32:024d0127")).unwrap();
        adler.update(b"abc");
        assert!(adler.verify().is_ok());
        let mut wrong = Digest::from_headers(&with("oc-checksum", "SHA1:00")).unwrap();
        wrong.update(b"abc");
        assert!(wrong.verify().is_err());
        assert!(Digest::from_headers(&with("oc-checksum", "MD5:00")).is_none());
    }

    #[test]
    fn adler_over_many_blocks_matches_the_definition() {
        let bytes: Vec<u8> = (0..70_000_u32).map(|n| 255 - (n % 3) as u8).collect();
        let (mut low, mut high) = (1_u32, 0_u32);
        for byte in &bytes {
            low = (low + u32::from(*byte)) % MOD_ADLER;
            high = (high + low) % MOD_ADLER;
        }
        let expected = format!("ADLER32:{:08x}", (high << 16) | low);
        let mut adler = Digest::from_headers(&with("oc-checksum", &expected)).unwrap();
        adler.update(&bytes[..12_345]);
        adler.update(&bytes[12_345..]);
        assert!(adler.verify().is_ok());
    }
}
