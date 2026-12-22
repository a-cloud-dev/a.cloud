use acloud_ical::Node;
use acloud_ical::card::{fields, first_text, has_photo, updated};

use super::model::{ContactSummary, ContactView};

pub fn view(node: &Node, book: &str, etag: &str) -> ContactView {
    let uid = first_text(node, "UID");
    ContactView {
        fields: fields(node),
        id: format!("{book}/{uid}"),
        uid,
        address_book_id: book.to_owned(),
        etag: etag.to_owned(),
        has_photo: has_photo(node),
        updated: updated(node),
    }
}

pub fn summary(node: &Node, book: &str, etag: &str) -> ContactSummary {
    let all = fields(node);
    let uid = first_text(node, "UID");
    ContactSummary {
        id: format!("{book}/{uid}"),
        uid,
        address_book_id: book.to_owned(),
        etag: etag.to_owned(),
        full_name: all.full_name,
        organization: all.organization,
        email: all.emails.first().map(|entry| entry.value.clone()),
        phone: all.phones.first().map(|entry| entry.value.clone()),
        labels: all.labels,
        is_favorite: all.is_favorite,
        has_photo: has_photo(node),
    }
}
