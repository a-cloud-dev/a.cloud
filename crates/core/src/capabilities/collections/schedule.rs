use std::collections::HashMap;

use acloud_ical::Node;

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Key};
use crate::calendar::{PersonBusy, address_key, address_keys, address_of, addresses_of, range};
use crate::collections::{Object, Role};
use crate::secret::unix_now;

use super::write::{Applied, Operation};

const WAITING: &str = include_str!("../../../sql/port/waiting.sql");
const NAMED: &str =
    "SELECT id, username FROM users WHERE id = ANY($1) AND NOT is_disabled AND NOT is_team";
const MAX_PEOPLE: usize = 200;
const SCANNED: i64 = 500;
const LOOKAHEAD: i64 = 366 * 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub key: Key,
    pub title: String,
    pub start: i64,
    pub organizer: String,
}

fn is_mine(value: &str, keys: &[String]) -> bool {
    address_key(value).is_some_and(|key| keys.contains(&key))
}

fn waiting(object: &Object, keys: &[String], now: i64) -> Option<Waiting> {
    let root = acloud_ical::parse(&object.data).ok()?;
    let head = root
        .nodes()
        .find(|node| node.name == "VEVENT" && node.get("RECURRENCE-ID").is_none())?;
    let is_asked = head.all("ATTENDEE").any(|prop| {
        prop.param("PARTSTAT")
            .is_some_and(|value| value.eq_ignore_ascii_case("NEEDS-ACTION"))
            && is_mine(&prop.value, keys)
    });
    let organizer = head.get("ORGANIZER")?;
    let is_cancelled = head
        .get("STATUS")
        .is_some_and(|prop| prop.value.eq_ignore_ascii_case("CANCELLED"));
    if !is_asked || is_cancelled || is_mine(&organizer.value, keys) {
        return None;
    }
    let next = range::occurrences(&object.data, now, now + LOOKAHEAD)
        .into_iter()
        .map(|instance| instance.start)
        .min()?;
    let named = organizer.param("CN").map(str::to_owned);
    Some(Waiting {
        key: Key {
            collection: object.collection_id.to_string(),
            uid: object.uid.clone(),
        },
        title: head.text("SUMMARY").unwrap_or_default(),
        start: next,
        organizer: named.unwrap_or_else(|| organizer.value.clone()),
    })
}

fn answer(root: &mut Node, keys: &[String], status: &str) -> bool {
    let mut is_invited = false;
    for node in root.nodes_mut().filter(|node| node.name == "VEVENT") {
        node.map_props(|prop| {
            if prop.name != "ATTENDEE" || !is_mine(&prop.value, keys) {
                return None;
            }
            is_invited = true;
            Some(
                prop.clone()
                    .with_param("PARTSTAT", status)
                    .without_param("RSVP"),
            )
        });
    }
    is_invited
}

impl Capabilities {
    pub async fn invitations(
        &self,
        invocation: &Invocation,
        limit: u32,
    ) -> CapabilityResult<Vec<Waiting>> {
        let actor = self.require_user(invocation).await?;
        let keys = address_keys(&self.dav.calendars.user_by_id(actor).await?);
        let now = unix_now();
        let rows: Vec<Object> = sqlx::query_as(WAITING)
            .bind(actor)
            .bind(now)
            .bind(SCANNED)
            .fetch_all(&self.db)
            .await?;
        let mut found: Vec<Waiting> = rows
            .iter()
            .filter_map(|object| waiting(object, &keys, now))
            .collect();
        found.sort_by_key(|invitation| invitation.start);
        found.truncate(limit.min(100) as usize);
        Ok(found)
    }

    pub async fn respond(
        &self,
        invocation: &Invocation,
        key: &Key,
        status: &str,
    ) -> CapabilityResult<Applied> {
        let actor = self.require_user(invocation).await?;
        if self.held_one(actor, &key.collection).await?.role != Role::Owner {
            return Err(CapabilityError::Denied);
        }
        let found = self.fetched(invocation, std::slice::from_ref(key)).await?;
        let object = found.items.first().ok_or(CapabilityError::NotFound)?;
        let keys = address_keys(&self.dav.calendars.user_by_id(actor).await?);
        let mut root = acloud_ical::parse(&object.data)
            .map_err(|error| CapabilityError::Invalid(error.to_string()))?;
        if !answer(&mut root, &keys, status) {
            return Err(CapabilityError::Invalid("you are not invited".into()));
        }
        let put = Operation::Put {
            key: key.clone(),
            data: root.render(),
            etag: Some(object.etag.clone()),
        };
        self.apply_operations(invocation, &[put]).await
    }

    pub async fn addresses(
        &self,
        invocation: &Invocation,
        people: &[i64],
    ) -> CapabilityResult<Vec<String>> {
        self.require_user(invocation).await?;
        if people.len() > MAX_PEOPLE {
            return Err(CapabilityError::Limit(format!(
                "at most {MAX_PEOPLE} people at once"
            )));
        }
        let found: Vec<(i64, String)> = sqlx::query_as(NAMED)
            .bind(people)
            .fetch_all(&self.db)
            .await?;
        let names: HashMap<i64, String> = found.into_iter().collect();
        people
            .iter()
            .map(|id| names.get(id).map(|name| address_of(name)))
            .collect::<Option<_>>()
            .ok_or(CapabilityError::NotFound)
    }

    pub async fn my_addresses(&self, invocation: &Invocation) -> CapabilityResult<Vec<String>> {
        let actor = self.require_user(invocation).await?;
        Ok(addresses_of(&self.dav.calendars.user_by_id(actor).await?))
    }

    pub async fn free_busy(
        &self,
        invocation: &Invocation,
        people: &[i64],
        start: i64,
        end: i64,
    ) -> CapabilityResult<Vec<PersonBusy>> {
        let actor = self.require_user(invocation).await?;
        let (from, to) = (start.saturating_mul(1000), end.saturating_mul(1000));
        Ok(self.dav.calendars.busy(actor, people, from, to).await?)
    }
}
