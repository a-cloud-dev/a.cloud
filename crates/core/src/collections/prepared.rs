use super::{Kind, MAX_OBJECT_BYTES, ical, vcard};
use crate::{Error, Result};

pub(super) struct Prepared {
    pub(super) uid: String,
    pub(super) component: String,
    pub(super) first_start: Option<i64>,
    pub(super) last_end: Option<i64>,
    pub(super) is_recurring: bool,
    pub(super) class: String,
    pub(super) search_text: String,
    pub(super) title: String,
    pub(super) categories: Vec<String>,
}

pub(super) fn prepare(kind: Kind, data: &str) -> Result<Prepared> {
    if data.len() > MAX_OBJECT_BYTES {
        return Err(Error::invalid("data", "the object is too large"));
    }
    match kind {
        Kind::Calendar => {
            let found = ical::extract(data)?;
            Ok(Prepared {
                uid: found.uid,
                component: found.component,
                first_start: found.first_start,
                last_end: found.last_end,
                is_recurring: found.is_recurring,
                class: found.class,
                search_text: found.search_text,
                title: found.title,
                categories: found.categories,
            })
        }
        Kind::AddressBook => {
            let found = vcard::extract(data)?;
            Ok(Prepared {
                uid: found.uid,
                component: "VCARD".to_owned(),
                first_start: None,
                last_end: None,
                is_recurring: false,
                class: "PUBLIC".to_owned(),
                search_text: found.search_text,
                title: found.title,
                categories: found.categories,
            })
        }
    }
}
