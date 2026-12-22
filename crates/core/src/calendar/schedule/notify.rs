use std::collections::BTreeMap;

use super::Delivery;
use crate::calendar::read::master;
use crate::calendar::service::Calendars;
use crate::notifications::NewNotification;
use acloud_ical::Node;

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

pub(crate) fn day_of(head: &Node) -> Option<String> {
    let value = head.get("DTSTART")?.value.trim().to_owned();
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
    (digits.len() == 8).then(|| format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..8]))
}

pub(crate) fn link(uid: &str, day: Option<&str>) -> String {
    match day {
        Some(day) => format!("/calendar?event={}&day={day}", encode(uid)),
        None => format!("/calendar?event={}", encode(uid)),
    }
}

fn day_in(data: &str) -> Option<String> {
    acloud_ical::parse(data)
        .ok()
        .and_then(|root| master(&root).ok().and_then(day_of))
}

fn title_of(data: &str) -> String {
    acloud_ical::parse(data)
        .ok()
        .and_then(|root| master(&root).ok().and_then(|head| head.text("SUMMARY")))
        .unwrap_or_default()
}

fn details(title: &str, who: &str, status: Option<&str>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::from([
        ("title".to_owned(), title.to_owned()),
        ("who".to_owned(), who.to_owned()),
    ]);
    if let Some(status) = status {
        found.insert("status".to_owned(), status.to_ascii_lowercase());
    }
    found
}

struct Notice<'a> {
    user: i64,
    kind: &'static str,
    title: String,
    who: &'a str,
    status: Option<&'a str>,
    href: String,
}

fn describe(delivery: &Delivery) -> Notice<'_> {
    match delivery {
        Delivery::Request {
            to,
            uid,
            data,
            is_new,
            who,
        } => Notice {
            user: *to,
            kind: if *is_new { "invite" } else { "update" },
            title: title_of(data),
            who,
            status: None,
            href: link(uid, day_in(data).as_deref()),
        },
        Delivery::Cancel { to, uid, data, who } => Notice {
            user: *to,
            kind: "cancel",
            title: title_of(data),
            who,
            status: None,
            href: link(uid, day_in(data).as_deref()),
        },
        Delivery::Reply {
            organizer,
            uid,
            title,
            who,
            status,
            day,
            ..
        } => Notice {
            user: *organizer,
            kind: "reply",
            title: title.clone(),
            who,
            status: Some(status.as_str()),
            href: link(uid, day.as_deref()),
        },
    }
}

impl Calendars {
    pub(super) async fn announce(&self, delivery: &Delivery) {
        let Notice {
            user,
            kind,
            title,
            who,
            status,
            href,
        } = describe(delivery);
        let text = match kind {
            "invite" => format!("{who} invited you to {title}"),
            "update" => format!("{who} changed {title}"),
            "cancel" => format!("{who} cancelled {title}"),
            _ => format!("{who} answered {title}"),
        };
        let pushed = self
            .notifications
            .push(
                user,
                NewNotification {
                    app: "calendar",
                    kind,
                    title: &text,
                    details: details(&title, who, status),
                    href: Some(&href),
                },
            )
            .await;
        if let Err(error) = pushed {
            tracing::warn!(%error, "a calendar notification was not stored");
        }
    }
}
