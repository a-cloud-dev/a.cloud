use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use crate::{Chip, Kind};

const DAY: i64 = 86_400;
const MAX_TOKENS: usize = 40;
const MAX_VALUES: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub text: String,
    pub people: Vec<String>,
    pub kinds: Vec<Kind>,
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub within: Option<String>,
    pub chips: Vec<Chip>,
}

impl Parsed {
    pub fn words(&self) -> String {
        self.text
            .split_whitespace()
            .filter(|word| !word.starts_with('-') && !word.starts_with('"'))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn tokens(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in input.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                current.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out.truncate(MAX_TOKENS);
    out
}

fn day_start(timestamp: i64) -> i64 {
    timestamp - timestamp.rem_euclid(DAY)
}

fn midnight(date: Date) -> i64 {
    date.to_zoned_datetime(TimeZone::UTC)
        .map_or(0, |moment| moment.timestamp().as_second())
}

fn parse_date(value: &str) -> Option<i64> {
    Date::strptime("%Y-%m-%d", value.trim()).ok().map(midnight)
}

fn today_of(now: i64) -> Date {
    Timestamp::from_second(now).map_or(Date::MIN, |moment| {
        moment.to_zoned_datetime(TimeZone::UTC).date()
    })
}

fn date_phrase(words: &[String], now: i64) -> Option<(usize, i64, i64, &'static str)> {
    let today = today_of(now);
    let monday = today.saturating_sub(today.weekday().to_monday_zero_offset().days());
    let month = today.first_of_month();
    let month_before = month.saturating_sub(1.month());
    let lower: Vec<String> = words.iter().take(2).map(|w| w.to_lowercase()).collect();
    let pair = (
        lower.first().map(String::as_str),
        lower.get(1).map(String::as_str),
    );
    let this_week = (midnight(monday), midnight(monday) + 7 * DAY, "diese Woche");
    let last_week = (midnight(monday) - 7 * DAY, midnight(monday), "letzte Woche");
    let this_month = (midnight(month), midnight(month) + 31 * DAY, "dieser Monat");
    let last_month = (midnight(month_before), midnight(month), "letzter Monat");
    let day = (day_start(now), day_start(now) + DAY, "heute");
    let yesterday = (day_start(now) - DAY, day_start(now), "gestern");
    let (used, (from, to, label)) = match pair {
        (Some("heute" | "today"), _) => (1, day),
        (Some("gestern" | "yesterday"), _) => (1, yesterday),
        (Some("diese" | "this"), Some("woche" | "week")) => (2, this_week),
        (Some("letzte" | "last"), Some("woche" | "week")) => (2, last_week),
        (Some("diesen" | "this"), Some("monat" | "month")) => (2, this_month),
        (Some("letzten" | "last"), Some("monat" | "month")) => (2, last_month),
        _ => return None,
    };
    Some((used, from, to, label))
}

fn unquote(value: &str) -> String {
    value.trim_matches('"').trim().to_owned()
}

struct Operator<'a> {
    name: &'a str,
    value: String,
}

fn split(token: &str) -> Option<Operator<'_>> {
    let (name, value) = token.split_once(':')?;
    let value = unquote(value);
    if value.is_empty() || name.is_empty() || token.starts_with('"') || token.starts_with('-') {
        return None;
    }
    Some(Operator { name, value })
}

fn apply(out: &mut Parsed, operator: &Operator<'_>) -> bool {
    let value = &operator.value;
    let day_end = |start: i64| start + DAY;
    match operator.name.to_lowercase().as_str() {
        "von" | "from" | "by" => {
            if out.people.len() < MAX_VALUES {
                out.people.push(value.to_lowercase());
            }
        }
        "typ" | "type" => {
            let kinds: Vec<Kind> = value.split(',').filter_map(Kind::parse).collect();
            if kinds.is_empty() {
                return false;
            }
            out.kinds.extend(kinds);
        }
        "in" => out.within = Some(value.to_lowercase()),
        "vor" | "before" => match parse_date(value) {
            Some(start) => out.before = Some(out.before.map_or(start, |old| old.min(start))),
            None => return false,
        },
        "nach" | "after" => match parse_date(value) {
            Some(start) => {
                let from = day_end(start);
                out.after = Some(out.after.map_or(from, |old| old.max(from)));
            }
            None => return false,
        },
        "am" | "on" => match parse_date(value) {
            Some(start) => {
                out.after = Some(out.after.map_or(start, |old| old.max(start)));
                out.before = Some(
                    out.before
                        .map_or(day_end(start), |old| old.min(day_end(start))),
                );
            }
            None => return false,
        },
        _ => return false,
    }
    out.chips.push(Chip {
        operator: operator.name.to_lowercase(),
        value: value.clone(),
    });
    true
}

pub fn parse(input: &str, now: i64) -> Parsed {
    let words = tokens(input);
    let mut out = Parsed::default();
    let mut plain: Vec<String> = Vec::new();
    let mut index = 0;
    while index < words.len() {
        if let Some((used, from, to, label)) = date_phrase(&words[index..], now) {
            out.after = Some(out.after.map_or(from, |old| old.max(from)));
            out.before = Some(out.before.map_or(to, |old| old.min(to)));
            out.chips.push(Chip {
                operator: "date".to_owned(),
                value: label.to_owned(),
            });
            index += used;
            continue;
        }
        let token = &words[index];
        let consumed = split(token).is_some_and(|operator| apply(&mut out, &operator));
        if !consumed {
            plain.push(token.clone());
        }
        index += 1;
    }
    out.text = plain.join(" ");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_781_000_000;

    #[test]
    fn recognised_operators_become_chips_and_leave_the_text() {
        let parsed = parse("von:anna typ:person \"exakte phrase\" -spam rechnung", NOW);
        assert_eq!(parsed.people, ["anna"]);
        assert_eq!(parsed.kinds, [Kind::Person]);
        assert_eq!(parsed.text, "\"exakte phrase\" -spam rechnung");
        assert_eq!(parsed.chips.len(), 2);
    }

    #[test]
    fn unknown_operators_and_bad_values_stay_plain_text() {
        let parsed = parse(
            "foo:bar typ:unsinn vor:gestern-nicht https://example.org",
            NOW,
        );
        assert!(parsed.chips.is_empty());
        assert!(parsed.text.contains("foo:bar") && parsed.text.contains("https://example.org"));
    }

    #[test]
    fn german_and_english_date_words_give_the_same_range() {
        for (german, english) in [
            ("heute", "today"),
            ("gestern", "yesterday"),
            ("diese woche", "this week"),
            ("letzte woche", "last week"),
            ("letzten monat", "last month"),
        ] {
            let a = parse(&format!("bericht {german}"), NOW);
            let b = parse(&format!("bericht {english}"), NOW);
            assert_eq!((a.after, a.before), (b.after, b.before), "{german}");
            assert!(a.after.is_some() && a.before.is_some());
            assert_eq!(a.text, "bericht");
        }
        let week = parse("letzte woche", NOW);
        assert_eq!(week.before.unwrap() - week.after.unwrap(), 7 * 86_400);
    }

    #[test]
    fn explicit_dates_give_day_boundaries() {
        let on = parse("am:2026-03-10", NOW);
        assert_eq!(on.before.unwrap() - on.after.unwrap(), 86_400);
        let range = parse("nach:2026-03-01 vor:2026-03-20", NOW);
        assert!(range.after.unwrap() < range.before.unwrap());
    }
}
