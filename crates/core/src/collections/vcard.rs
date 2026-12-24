use std::collections::BTreeSet;

use calcard::vcard::{VCard, VCardProperty, VCardValue};

use super::MAX_OBJECT_BYTES;
use crate::{Error, Result};

const MAX_SEARCH_TEXT: usize = 2048;
const MAX_TITLE: usize = 200;
const MAX_CATEGORIES: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extracted {
    pub uid: String,
    pub search_text: String,
    pub title: String,
    pub categories: Vec<String>,
}

fn invalid(reason: &str) -> Error {
    Error::invalid("address-data", reason)
}

fn parse(data: &str) -> Result<VCard> {
    VCard::parse(data).map_err(|_| invalid("not a valid vCard"))
}

fn texts(values: &[VCardValue]) -> Vec<String> {
    values
        .iter()
        .filter_map(|value| match value {
            VCardValue::Text(text) => Some(text.clone()),
            VCardValue::Component(parts) => Some(parts.join(" ")),
            _ => None,
        })
        .collect()
}

pub fn values_of(data: &str, property: &str) -> Vec<String> {
    let Ok(card) = VCard::parse(data) else {
        return Vec::new();
    };
    card.entries
        .iter()
        .filter(|entry| entry.name.as_str().eq_ignore_ascii_case(property))
        .flat_map(|entry| texts(&entry.values))
        .collect()
}

pub fn extract(data: &str) -> Result<Extracted> {
    if data.len() > MAX_OBJECT_BYTES {
        return Err(Error::invalid("data", "the object is too large"));
    }
    let card = parse(data)?;
    let uid = card
        .entries
        .iter()
        .find(|entry| entry.name == VCardProperty::Uid)
        .and_then(|entry| texts(&entry.values).into_iter().next())
        .filter(|uid| !uid.is_empty())
        .ok_or_else(|| invalid("the card has no UID"))?;
    let has_name = card
        .entries
        .iter()
        .any(|entry| entry.name == VCardProperty::Fn);
    if !has_name {
        return Err(invalid("the card has no FN"));
    }
    let wanted = [
        VCardProperty::Fn,
        VCardProperty::N,
        VCardProperty::Nickname,
        VCardProperty::Email,
        VCardProperty::Tel,
        VCardProperty::Org,
    ];
    let mut text = String::new();
    for entry in card
        .entries
        .iter()
        .filter(|entry| wanted.contains(&entry.name))
    {
        for part in texts(&entry.values) {
            text.push_str(&part);
            text.push(' ');
        }
    }
    Ok(Extracted {
        uid,
        search_text: text.to_lowercase().chars().take(MAX_SEARCH_TEXT).collect(),
        title: title(&card),
        categories: categories(&card),
    })
}

fn title(card: &VCard) -> String {
    card.entries
        .iter()
        .find(|entry| entry.name == VCardProperty::Fn)
        .and_then(|entry| texts(&entry.values).into_iter().next())
        .map(|text| text.chars().take(MAX_TITLE).collect())
        .unwrap_or_default()
}

fn categories(card: &VCard) -> Vec<String> {
    let found: BTreeSet<String> = card
        .entries
        .iter()
        .filter(|entry| entry.name == VCardProperty::Categories)
        .flat_map(|entry| texts(&entry.values))
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect();
    found.into_iter().take(MAX_CATEGORIES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:card-1\r\nFN:Ada Lovelace\r\nN:Lovelace;Ada;;;\r\nEMAIL;TYPE=work:ada@example.org\r\nTEL:+49 30 1234\r\nORG:Analytical Engines\r\nEND:VCARD\r\n";

    #[test]
    fn cards_get_a_uid_and_searchable_text() {
        let found = extract(CARD).unwrap();
        assert_eq!(found.uid, "card-1");
        for needle in [
            "ada lovelace",
            "ada@example.org",
            "+49 30 1234",
            "analytical",
        ] {
            assert!(found.search_text.contains(needle), "{needle}");
        }
    }

    #[test]
    fn cards_without_uid_or_name_are_refused() {
        assert!(extract(&CARD.replace("UID:card-1\r\n", "")).is_err());
        assert!(extract(&CARD.replace("FN:Ada Lovelace\r\n", "")).is_err());
        assert!(extract("nope").is_err());
    }

    #[test]
    fn property_values_are_listed_by_name() {
        assert_eq!(values_of(CARD, "email"), ["ada@example.org"]);
        assert_eq!(values_of(CARD, "FN"), ["Ada Lovelace"]);
        assert!(values_of(CARD, "NOTE").is_empty());
    }
}
