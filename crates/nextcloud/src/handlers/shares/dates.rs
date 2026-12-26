use jiff::civil::Date;
use jiff::tz::Offset;
use jiff::{Timestamp, ToSpan};

pub(super) fn parse(text: &str) -> Option<i64> {
    let text = text.trim().get(..10)?;
    let mut parts = text.split('-');
    let (year, month) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let day: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=31).contains(&day) {
        return None;
    }
    let first = Date::new(year, month, 1).ok()?;
    let last_second = first.checked_add((day - 1).days()).ok()?.at(23, 59, 59, 0);
    let end = Offset::UTC.to_timestamp(last_second).ok()?;
    Some(end.as_second())
}

pub(super) fn format(timestamp: i64) -> Option<String> {
    let day = Timestamp::from_second(timestamp).ok()?;
    let day = Offset::UTC.to_datetime(day).date();
    Some(format!("{day} 00:00:00"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_through_the_end_of_the_day() {
        let end_of_day = parse("2026-03-04").expect("date");

        assert_eq!(format(end_of_day).as_deref(), Some("2026-03-04 00:00:00"));
        assert_eq!(parse("1970-01-01"), Some(86_399));
        assert_eq!(parse("2026-02-31"), parse("2026-03-03"));
        assert_eq!(parse("2026-03-04T10:11:12.000Z"), Some(end_of_day));
    }

    #[test]
    fn rejects_malformed_dates() {
        assert_eq!(parse("tomorrow"), None);
        assert_eq!(parse("2026-13-01"), None);
        assert_eq!(parse("2026-03-32"), None);
    }
}
