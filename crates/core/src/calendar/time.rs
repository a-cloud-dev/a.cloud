use std::str::FromStr;

use calcard::common::timezone::Tz;
use chrono::{Duration, LocalResult, NaiveDate, NaiveDateTime, TimeZone};

use crate::{Error, Result};
use acloud_ical::Prop;

const LOCAL_FORMAT: &str = "%Y-%m-%dT%H:%M:%S";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    Date(NaiveDate),
    Floating(NaiveDateTime),
    Utc(NaiveDateTime),
    Zoned(String, NaiveDateTime),
}

fn bad(reason: &str) -> Error {
    Error::invalid("time", reason)
}

pub fn parse_local(text: &str) -> Result<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text, LOCAL_FORMAT).map_err(|_| bad("not a local date time"))
}

pub fn format_local(value: NaiveDateTime) -> String {
    value.format(LOCAL_FORMAT).to_string()
}

fn parse_ics_datetime(text: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text.trim_end_matches('Z'), "%Y%m%dT%H%M%S").ok()
}

pub fn zone(name: &str) -> Option<Tz> {
    Tz::from_str(name).ok()
}

impl When {
    pub fn parse(prop: &Prop) -> Result<Self> {
        let value = prop.value.trim();
        let is_date =
            prop.param("VALUE") == Some("DATE") || (value.len() == 8 && !value.contains('T'));
        if is_date {
            return NaiveDate::parse_from_str(value, "%Y%m%d")
                .map(Self::Date)
                .map_err(|_| bad("not a date"));
        }
        let local = parse_ics_datetime(value).ok_or_else(|| bad("not a date time"))?;
        Ok(match (value.ends_with('Z'), prop.param("TZID")) {
            (true, _) => Self::Utc(local),
            (false, Some(name)) => Self::Zoned(name.to_owned(), local),
            (false, None) => Self::Floating(local),
        })
    }

    pub fn build(local: NaiveDateTime, zone: Option<&str>, is_all_day: bool) -> Self {
        match zone {
            _ if is_all_day => Self::Date(local.date()),
            Some("UTC" | "Etc/UTC") => Self::Utc(local),
            Some(name) => Self::Zoned(name.to_owned(), local),
            None => Self::Floating(local),
        }
    }

    pub fn local(&self) -> NaiveDateTime {
        match self {
            Self::Date(date) => date.and_hms_opt(0, 0, 0).unwrap_or_default(),
            Self::Floating(local) | Self::Utc(local) | Self::Zoned(_, local) => *local,
        }
    }

    pub fn zone_name(&self) -> Option<String> {
        match self {
            Self::Utc(_) => Some("UTC".to_owned()),
            Self::Zoned(name, _) => Some(name.clone()),
            Self::Date(_) | Self::Floating(_) => None,
        }
    }

    pub const fn is_date(&self) -> bool {
        matches!(self, Self::Date(_))
    }

    pub fn with_local(&self, local: NaiveDateTime) -> Self {
        match self {
            Self::Date(_) => Self::Date(local.date()),
            Self::Floating(_) => Self::Floating(local),
            Self::Utc(_) => Self::Utc(local),
            Self::Zoned(name, _) => Self::Zoned(name.clone(), local),
        }
    }

    pub fn instant(&self) -> i64 {
        match self {
            Self::Zoned(name, local) => {
                zone(name).map_or_else(|| local.and_utc().timestamp(), |tz| resolve(&tz, *local))
            }
            other => other.local().and_utc().timestamp(),
        }
    }

    pub fn prop(&self, name: &str) -> Prop {
        match self {
            Self::Date(date) => Prop::new(
                name,
                &[("VALUE", "DATE")],
                &date.format("%Y%m%d").to_string(),
            ),
            Self::Floating(local) => {
                Prop::new(name, &[], &local.format("%Y%m%dT%H%M%S").to_string())
            }
            Self::Utc(local) => {
                Prop::new(name, &[], &format!("{}Z", local.format("%Y%m%dT%H%M%S")))
            }
            Self::Zoned(tz, local) => Prop::new(
                name,
                &[("TZID", tz)],
                &local.format("%Y%m%dT%H%M%S").to_string(),
            ),
        }
    }

    pub fn until_value(&self, local: NaiveDateTime) -> String {
        match self {
            Self::Date(_) => local.format("%Y%m%d").to_string(),
            Self::Floating(_) => local.format("%Y%m%dT%H%M%S").to_string(),
            Self::Utc(_) => format!("{}Z", local.format("%Y%m%dT%H%M%S")),
            Self::Zoned(name, _) => {
                let seconds = zone(name)
                    .map_or_else(|| local.and_utc().timestamp(), |tz| resolve(&tz, local));
                let utc = chrono::DateTime::from_timestamp(seconds, 0)
                    .unwrap_or_default()
                    .naive_utc();
                format!("{}Z", utc.format("%Y%m%dT%H%M%S"))
            }
        }
    }
}

pub fn resolve(tz: &Tz, local: NaiveDateTime) -> i64 {
    let guess = match tz.from_local_datetime(&local) {
        LocalResult::Single(moment) | LocalResult::Ambiguous(moment, _) => moment.timestamp(),
        LocalResult::None => local.and_utc().timestamp(),
    };
    let back = tz
        .timestamp_opt(guess, 0)
        .single()
        .map(|moment| moment.naive_local());
    if back == Some(local) {
        return guess;
    }
    let earlier = local - Duration::days(1);
    let before = match tz.from_local_datetime(&earlier) {
        LocalResult::Single(moment) | LocalResult::Ambiguous(moment, _) => moment.timestamp(),
        LocalResult::None => return guess,
    };
    local.and_utc().timestamp() - (earlier.and_utc().timestamp() - before)
}

pub fn local_of(name: Option<&str>, seconds: i64) -> NaiveDateTime {
    let utc = chrono::DateTime::from_timestamp(seconds, 0).unwrap_or_default();
    match name.and_then(zone) {
        Some(tz) => tz.from_utc_datetime(&utc.naive_utc()).naive_local(),
        None => utc.naive_utc(),
    }
}

pub fn day_span(name: Option<&str>, now_seconds: i64) -> (i64, i64, i64) {
    let date = local_of(name, now_seconds).date();
    let at = |day: NaiveDate| {
        When::build(day.and_hms_opt(0, 0, 0).unwrap_or_default(), name, false).instant()
    };

    (
        at(date),
        at(date + Duration::days(1)),
        at(date + Duration::days(2)),
    )
}

pub fn parse_duration(text: &str) -> Option<i64> {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let body = rest.strip_prefix('P')?;
    let (mut total, mut number, mut in_time) = (0_i64, String::new(), false);
    for character in body.chars() {
        match character {
            'T' => in_time = true,
            '0'..='9' => number.push(character),
            unit => {
                let value: i64 = number.parse().ok()?;
                number.clear();
                total += value
                    * match (unit, in_time) {
                        ('W', false) => 604_800,
                        ('D', false) => 86_400,
                        ('H', true) => 3600,
                        ('M', true) => 60,
                        ('S', true) => 1,
                        _ => return None,
                    };
            }
        }
    }
    number.is_empty().then_some(sign * total)
}

pub fn format_duration(seconds: i64, is_all_day: bool) -> String {
    let seconds = seconds.max(0);
    if is_all_day {
        return format!("P{}D", (seconds / 86_400).max(1));
    }
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (hours, minutes, secs) = (rest / 3600, rest % 3600 / 60, rest % 60);
    let mut out = String::from("P");
    if days > 0 {
        out.push_str(&format!("{days}D"));
    }
    if rest > 0 || days == 0 {
        out.push('T');
        if hours > 0 {
            out.push_str(&format!("{hours}H"));
        }
        if minutes > 0 {
            out.push_str(&format!("{minutes}M"));
        }
        if secs > 0 || (hours == 0 && minutes == 0) {
            out.push_str(&format!("{secs}S"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_round_trip() {
        for (text, seconds) in [
            ("PT1H", 3600),
            ("PT1H30M", 5400),
            ("P1D", 86_400),
            ("P1DT2H", 93_600),
            ("PT0S", 0),
        ] {
            assert_eq!(parse_duration(text), Some(seconds));
            assert_eq!(
                parse_duration(&format_duration(seconds, false)),
                Some(seconds)
            );
        }
        assert_eq!(parse_duration("P2W"), Some(1_209_600));
        assert_eq!(parse_duration("-PT15M"), Some(-900));
        assert_eq!(format_duration(172_800, true), "P2D");
        assert_eq!(parse_duration("nonsense"), None);
    }

    #[test]
    fn zones_resolve_gaps_and_folds() {
        let berlin = zone("Europe/Berlin").unwrap();
        let gap = parse_local("2026-03-29T02:30:00").unwrap();
        let fold = parse_local("2026-10-25T02:30:00").unwrap();
        assert_eq!(
            resolve(&berlin, gap),
            parse_local("2026-03-29T01:30:00")
                .unwrap()
                .and_utc()
                .timestamp()
        );
        assert_eq!(
            resolve(&berlin, fold),
            parse_local("2026-10-25T00:30:00")
                .unwrap()
                .and_utc()
                .timestamp()
        );
        let summer = When::Zoned(
            "Europe/Berlin".into(),
            parse_local("2026-07-01T09:00:00").unwrap(),
        );
        assert_eq!(
            summer.instant(),
            parse_local("2026-07-01T07:00:00")
                .unwrap()
                .and_utc()
                .timestamp()
        );
        assert_eq!(
            local_of(Some("Europe/Berlin"), summer.instant()),
            parse_local("2026-07-01T09:00:00").unwrap()
        );
    }

    #[test]
    fn values_are_read_in_all_four_forms() {
        let utc = When::parse(&Prop::new("DTSTART", &[], "20260310T090000Z")).unwrap();
        let zoned = When::parse(&Prop::new(
            "DTSTART",
            &[("TZID", "Europe/Berlin")],
            "20260310T090000",
        ))
        .unwrap();
        let floating = When::parse(&Prop::new("DTSTART", &[], "20260310T090000")).unwrap();
        let date = When::parse(&Prop::new("DTSTART", &[("VALUE", "DATE")], "20260310")).unwrap();
        assert_eq!(utc.zone_name().as_deref(), Some("UTC"));
        assert_eq!(zoned.zone_name().as_deref(), Some("Europe/Berlin"));
        assert!(floating.zone_name().is_none() && date.is_date());
        assert_eq!(zoned.prop("DTSTART").value, "20260310T090000");
        assert_eq!(date.prop("DTSTART").param("VALUE"), Some("DATE"));
    }
}
