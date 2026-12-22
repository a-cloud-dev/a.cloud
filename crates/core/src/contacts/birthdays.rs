use chrono::{Datelike, NaiveDate};

use super::service::{Contacts, parse_card};
use super::views;
use crate::collections::Kind;
use crate::{Error, Result};
use acloud_ical::card;

pub const MAX_BIRTHDAY_DAYS: i64 = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Birthday {
    pub id: String,
    pub uid: String,
    pub address_book_id: String,
    pub name: String,
    pub date: NaiveDate,
    pub birth_year: Option<i32>,
}

impl Birthday {
    pub fn age(&self) -> Option<i32> {
        self.birth_year
            .map(|year| self.date.year() - year)
            .filter(|age| *age >= 0)
    }
}

fn month_and_day(text: &str) -> Option<(Option<i32>, u32, u32)> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if text.starts_with("--") && digits.len() == 4 {
        return Some((None, digits[..2].parse().ok()?, digits[2..].parse().ok()?));
    }
    let date = NaiveDate::parse_from_str(text.get(..10)?, "%Y-%m-%d").ok()?;
    let year = Some(date.year()).filter(|year| *year > 1);
    Some((year, date.month(), date.day()))
}

fn occurrence(year: i32, month: u32, day: u32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(year, month, day).or_else(|| {
        (month == 2 && day == 29)
            .then(|| NaiveDate::from_ymd_opt(year, 2, 28))
            .flatten()
    })
}

fn within(text: &str, from: NaiveDate, to: NaiveDate) -> Vec<(NaiveDate, Option<i32>)> {
    let Some((birth_year, month, day)) = month_and_day(text) else {
        return Vec::new();
    };
    (from.year()..=to.year())
        .filter(|year| birth_year.is_none_or(|born| *year >= born))
        .filter_map(|year| occurrence(year, month, day))
        .filter(|date| *date >= from && *date <= to)
        .map(|date| (date, birth_year))
        .collect()
}

impl Contacts {
    pub async fn birthdays(&self, user: i64, from: &str, to: &str) -> Result<Vec<Birthday>> {
        let parse = |field: &'static str, text: &str| {
            NaiveDate::parse_from_str(text, "%Y-%m-%d")
                .map_err(|_| Error::invalid(field, "use YYYY-MM-DD"))
        };
        let (from, to) = (parse("from", from)?, parse("to", to)?);
        if to < from || (to - from).num_days() > MAX_BIRTHDAY_DAYS {
            return Err(Error::invalid("to", "use a range of at most 800 days"));
        }
        let mut found = Vec::new();
        for entry in self
            .books(user)
            .await?
            .iter()
            .filter(|entry| entry.role.sees_details())
        {
            let objects = self
                .collections
                .search(
                    entry.collection.owner_id,
                    Kind::AddressBook,
                    &entry.collection.uri,
                    None,
                )
                .await?;
            for object in objects {
                let Ok(node) = parse_card(&object.data) else {
                    continue;
                };
                let summary = views::summary(&node, &entry.home_uri, &object.etag);
                let Some(text) = card::fields(&node).birthday else {
                    continue;
                };
                for (date, birth_year) in within(&text, from, to) {
                    found.push(Birthday {
                        id: summary.id.clone(),
                        uid: summary.uid.clone(),
                        address_book_id: summary.address_book_id.clone(),
                        name: summary.full_name.clone(),
                        date,
                        birth_year,
                    });
                }
            }
        }
        found.sort_by_key(|entry| (entry.date, entry.name.to_lowercase(), entry.id.clone()));
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap_or_default()
    }

    #[test]
    fn a_birthday_with_a_year_repeats_and_counts_the_age() {
        let found = within("1980-04-01", day(2026, 1, 1), day(2027, 12, 31));
        assert_eq!(
            found,
            vec![(day(2026, 4, 1), Some(1980)), (day(2027, 4, 1), Some(1980))]
        );
    }

    #[test]
    fn a_birthday_without_a_year_is_read_from_both_notations() {
        let april = (day(2026, 4, 1), day(2026, 4, 30));
        let expected = vec![(day(2026, 4, 12), None)];
        assert_eq!(within("--0412", april.0, april.1), expected);
        assert_eq!(within("--04-12", april.0, april.1), expected);
    }

    #[test]
    fn nobody_has_a_birthday_before_birth_and_leap_days_move_to_the_28th() {
        assert!(within("2030-04-01", day(2026, 1, 1), day(2026, 12, 31)).is_empty());
        assert_eq!(
            within("2000-02-29", day(2026, 2, 1), day(2026, 3, 31)),
            vec![(day(2026, 2, 28), Some(2000))]
        );
        assert!(within("garbage", day(2026, 1, 1), day(2026, 12, 31)).is_empty());
    }
}
