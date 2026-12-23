use calcard::common::timezone::Tz;
use calcard::icalendar::ICalendar;
use calcard::icalendar::dates::TimeOrDelta;

pub(crate) const MAX_OCCURRENCES: usize = 1_000;
const EXPANSION: usize = 5_000;
const FIRST_TRIES: [usize; 2] = [64, 512];

pub struct Span {
    pub start: i64,
    pub end: i64,
}

fn spans(calendar: &ICalendar, limit: usize) -> Vec<Span> {
    calendar
        .expand_dates(Tz::UTC, limit)
        .events
        .iter()
        .map(|event| {
            let start = event.start.timestamp();
            let end = match &event.end {
                TimeOrDelta::Time(time) => time.timestamp(),
                TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
            };
            Span { start, end }
        })
        .collect()
}

fn expanded(calendar: &ICalendar, data: &str, to: i64) -> Vec<Span> {
    let is_plain =
        data.contains("RRULE") && !data.contains("RECURRENCE-ID") && !data.contains("RDATE");
    let tries: &[usize] = if is_plain { &FIRST_TRIES } else { &[] };
    for limit in tries {
        let found = spans(calendar, *limit);
        if found.iter().any(|span| span.start >= to) {
            return found;
        }
    }
    spans(calendar, EXPANSION)
}

pub fn occurrences(data: &str, from: i64, to: i64) -> Vec<Span> {
    let Some(calendar) = crate::collections::ical::expandable(data) else {
        return Vec::new();
    };
    expanded(&calendar, data, to)
        .into_iter()
        .filter(|Span { start, end }| {
            *start < to && (*end > from || (end == start && *start >= from))
        })
        .take(MAX_OCCURRENCES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::occurrences;

    const WEEKLY: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly\r\nDTSTART;TZID=Europe/Berlin:20260325T090000\r\nDTEND;TZID=Europe/Berlin:20260325T100000\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nEXDATE;TZID=Europe/Berlin:20260408T090000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    const HOUR: i64 = 3600;
    const FIRST: i64 = 1_774_425_600;
    const WEEK: i64 = 7 * 24 * HOUR;

    #[test]
    fn a_series_keeps_its_wall_clock_across_the_clock_change() {
        let found = occurrences(WEEKLY, FIRST, FIRST + 4 * WEEK);
        let starts: Vec<i64> = found.iter().map(|span| span.start).collect();
        assert_eq!(starts, [FIRST, FIRST + WEEK - HOUR]);
        assert!(found.iter().all(|span| span.end - span.start == HOUR));
    }

    #[test]
    fn only_spans_that_touch_the_window_count() {
        assert!(occurrences(WEEKLY, FIRST + HOUR, FIRST + 2 * HOUR).is_empty());
        assert_eq!(
            occurrences(WEEKLY, FIRST + HOUR - 1, FIRST + 2 * HOUR).len(),
            1
        );
    }

    #[test]
    fn an_endless_series_is_followed_as_far_as_the_window_lies() {
        let daily = WEEKLY
            .replace("FREQ=WEEKLY;COUNT=3", "FREQ=DAILY")
            .replace("EXDATE;TZID=Europe/Berlin:20260408T090000\r\n", "");
        let later = FIRST + 700 * 24 * HOUR;
        assert_eq!(occurrences(&daily, later, later + WEEK).len(), 7);
    }
}
