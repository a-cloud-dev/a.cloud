use std::collections::BTreeMap;

use super::Delivery;
use crate::calendar::read::master;
use crate::calendar::service::Calendars;
use crate::notifications::NewNotification;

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
}

fn describe(delivery: &Delivery) -> Notice<'_> {
    match delivery {
        Delivery::Request {
            to,
            data,
            is_new,
            who,
            ..
        } => Notice {
            user: *to,
            kind: if *is_new { "invite" } else { "update" },
            title: title_of(data),
            who,
            status: None,
        },
        Delivery::Cancel { to, data, who, .. } => Notice {
            user: *to,
            kind: "cancel",
            title: title_of(data),
            who,
            status: None,
        },
        Delivery::Reply {
            organizer,
            title,
            who,
            status,
            ..
        } => Notice {
            user: *organizer,
            kind: "reply",
            title: title.clone(),
            who,
            status: Some(status.as_str()),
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
                    href: None,
                },
            )
            .await;
        if let Err(error) = pushed {
            tracing::warn!(%error, "a calendar notification was not stored");
        }
    }
}
