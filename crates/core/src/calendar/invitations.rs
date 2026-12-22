use super::range;
use super::read::{master, view};
use super::schedule::{key_of as address_key, keys_of_user as address_keys};
use super::service::Calendars;
use crate::Result;
use crate::collections::Object;
use crate::secret::unix_now;
use acloud_ical::Node;

const OPEN: &str = include_str!("../../sql/schedule/open_invitations.sql");
const SCAN_LIMIT: i64 = 500;
const LOOKAHEAD_SECONDS: i64 = 366 * 86_400;
const EXPANSION: usize = 2_000;

#[derive(sqlx::FromRow)]
struct Row {
    #[sqlx(flatten)]
    object: Object,
    collection_uri: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub event_id: String,
    pub calendar_id: String,
    pub uid: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub organizer_name: String,
    pub organizer_email: String,
}

fn is_cancelled(node: &Node) -> bool {
    node.get("STATUS")
        .is_some_and(|prop| prop.value.eq_ignore_ascii_case("CANCELLED"))
}

fn invitation_of(row: &Row, keys: &[String], now: i64) -> Result<Option<Invitation>> {
    let Ok(root) = acloud_ical::parse(&row.object.data) else {
        return Ok(None);
    };
    let Ok(head) = master(&root) else {
        return Ok(None);
    };
    let waiting = head.all("ATTENDEE").any(|prop| {
        prop.param("PARTSTAT")
            .is_some_and(|value| value.eq_ignore_ascii_case("NEEDS-ACTION"))
            && address_key(&prop.value).is_some_and(|key| keys.contains(&key))
    });
    let boss = head.get("ORGANIZER");
    let is_own = boss
        .and_then(|prop| address_key(&prop.value))
        .is_none_or(|key| keys.contains(&key));
    if !waiting || is_own || is_cancelled(head) {
        return Ok(None);
    }
    let Ok(event) = view(&root, &row.collection_uri) else {
        return Ok(None);
    };
    let upcoming = range::occurrences(
        &root,
        &row.object.data,
        &event.id,
        now,
        now + LOOKAHEAD_SECONDS,
        EXPANSION,
    )?;
    let Some(next) = upcoming
        .occurrences
        .iter()
        .min_by_key(|occurrence| occurrence.start_ms)
    else {
        return Ok(None);
    };
    let email = boss.map(|prop| {
        prop.value
            .trim_start_matches("mailto:")
            .trim_start_matches("MAILTO:")
            .to_owned()
    });
    Ok(Some(Invitation {
        event_id: event.id.clone(),
        calendar_id: row.collection_uri.clone(),
        uid: event.uid.clone(),
        title: event.fields.title.clone(),
        start_ms: next.start_ms,
        end_ms: next.end_ms,
        organizer_name: boss
            .and_then(|prop| prop.param("CN").map(str::to_owned))
            .unwrap_or_default(),
        organizer_email: email.unwrap_or_default(),
    }))
}

impl Calendars {
    pub async fn open_invitations(&self, user: i64, limit: usize) -> Result<Vec<Invitation>> {
        let owner = self.user_by_id(user).await?;
        let keys = address_keys(&owner);
        let now = unix_now();
        let rows: Vec<Row> = sqlx::query_as(OPEN)
            .bind(user)
            .bind(now)
            .bind(SCAN_LIMIT)
            .fetch_all(self.collections.pool())
            .await?;
        let mut found: Vec<Invitation> = Vec::new();
        for row in rows {
            if let Some(invitation) = invitation_of(&row, &keys, now)? {
                found.push(invitation);
            }
        }
        found.sort_by_key(|invitation| (invitation.start_ms, invitation.event_id.clone()));
        found.truncate(limit);
        Ok(found)
    }
}
