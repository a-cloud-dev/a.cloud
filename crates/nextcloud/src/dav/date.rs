use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::Timestamp;

pub(crate) fn system_time(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or(0))
}

pub(crate) fn http_date(seconds: i64) -> String {
    httpdate::fmt_http_date(system_time(seconds))
}

pub(crate) fn parse_http_date(value: &str) -> Option<i64> {
    let parsed = httpdate::parse_http_date(value).ok()?;
    let elapsed = parsed.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(elapsed.as_secs()).ok()
}

pub(crate) fn iso_date(seconds: i64) -> String {
    Timestamp::from_second(seconds.max(0))
        .unwrap_or(Timestamp::MAX)
        .strftime("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rfc_1123() {
        assert_eq!(http_date(1_136_214_245), "Mon, 02 Jan 2006 15:04:05 GMT");
        assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
    }

    #[test]
    fn parses_what_it_formats() {
        assert_eq!(
            parse_http_date("Mon, 02 Jan 2006 15:04:05 GMT"),
            Some(1_136_214_245)
        );
        assert_eq!(parse_http_date("nonsense"), None);
    }

    #[test]
    fn formats_iso_dates_including_leap_days() {
        assert_eq!(iso_date(0), "1970-01-01T00:00:00+00:00");
        assert_eq!(iso_date(1_709_210_096), "2024-02-29T12:34:56+00:00");
        assert_eq!(iso_date(4_102_444_799), "2099-12-31T23:59:59+00:00");
    }
}
