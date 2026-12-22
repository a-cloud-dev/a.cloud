use super::address::{key_of, keys_of_user, organizer};
use super::inbox::itip;
use super::prepare::strip_personal;
use super::{Delivery, Prepared};
use crate::calendar::read::master;
use crate::calendar::service::Calendars;
use crate::collections::{Action, Kind, Object, Op};
use crate::files::Condition;
use crate::secret::random_token;
use crate::users::User;
use crate::{Error, Result};
use acloud_ical::{Item, Node, Prop};

const OBJECT_ANY: &str = include_str!("../../../sql/schedule/object_any.sql");
const DEFAULT: &str = include_str!("../../../sql/schedule/default_calendar.sql");
const USER_BY_EMAIL: &str = include_str!("../../../sql/schedule/user_by_email.sql");
const USER_BY_USERNAME: &str = include_str!("../../../sql/schedule/user_by_username.sql");
const USER_BY_ID: &str = include_str!("../../../sql/schedule/user_by_id.sql");

#[derive(sqlx::FromRow)]
struct Found {
    #[sqlx(flatten)]
    object: Object,
    collection_uri: String,
}

fn organizer_key(root: &Node) -> Option<String> {
    master(root)
        .ok()
        .and_then(|head| organizer(head))
        .and_then(|prop| key_of(&prop.value))
}

fn clean_uri(uid: &str) -> String {
    let base: String = uid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    if base.is_empty() {
        random_token(16).to_lowercase()
    } else {
        base
    }
}

impl Calendars {
    pub(super) async fn user_for_key(&self, key: &str) -> Result<Option<User>> {
        let pool = self.collections.pool();
        if let Some(email) = key.strip_prefix("mailto:") {
            return Ok(sqlx::query_as(USER_BY_EMAIL)
                .bind(email)
                .fetch_optional(pool)
                .await?);
        }
        if let Some(name) = key.strip_prefix("user:") {
            return Ok(sqlx::query_as(USER_BY_USERNAME)
                .bind(name)
                .fetch_optional(pool)
                .await?);
        }
        Ok(None)
    }

    pub async fn user_for_address(&self, key: &str) -> Result<Option<User>> {
        self.user_for_key(key).await
    }

    pub async fn user_by_id(&self, id: i64) -> Result<User> {
        let found: Option<User> = sqlx::query_as(USER_BY_ID)
            .bind(id)
            .fetch_optional(self.collections.pool())
            .await?;
        found.ok_or(Error::NotFound)
    }

    async fn existing(&self, owner: i64, uid: &str) -> Result<Option<Found>> {
        Ok(sqlx::query_as(OBJECT_ANY)
            .bind(owner)
            .bind(uid)
            .fetch_optional(self.collections.pool())
            .await?)
    }

    async fn put_for(&self, owner: i64, calendar: &str, uri: &str, data: String) -> Result<()> {
        let op = Op {
            calendar: calendar.to_owned(),
            uri: uri.to_owned(),
            action: Action::Put {
                data,
                condition: Condition::None,
            },
        };
        self.collections
            .deliver(owner, Kind::Calendar, &[op])
            .await?;
        Ok(())
    }

    async fn deliver_request(&self, to: i64, uid: &str, data: &str) -> Result<()> {
        let mut root = acloud_ical::parse(data)?;
        let boss = organizer_key(&root).ok_or(Error::NotFound)?;
        strip_personal(&mut root);
        let existing = self.existing(to, uid).await?;
        if let Some(found) = &existing {
            let current = acloud_ical::parse(&found.object.data)?;
            if organizer_key(&current).as_deref() != Some(boss.as_str()) {
                return Err(Error::Forbidden);
            }
            carry_personal(&current, &mut root);
        }
        let text = root.render();
        match existing {
            Some(found) => {
                self.put_for(to, &found.collection_uri, &found.object.uri, text.clone())
                    .await?
            }
            None => {
                self.collections
                    .ensure_if_default(to, Kind::Calendar, "personal")
                    .await?;
                let calendar: String = sqlx::query_scalar(DEFAULT)
                    .bind(to)
                    .fetch_one(self.collections.pool())
                    .await?;
                let mut uri = format!("{}.ics", clean_uri(uid));
                if self
                    .collections
                    .object(to, Kind::Calendar, &calendar, &uri)
                    .await
                    .is_ok()
                {
                    uri = format!("{}-{}.ics", clean_uri(uid), random_token(6).to_lowercase());
                }
                self.put_for(to, &calendar, &uri, text.clone()).await?;
            }
        }
        self.store_message(to, "REQUEST", uid, &itip("REQUEST", &text))
            .await
    }

    async fn deliver_cancel(&self, to: i64, uid: &str, data: &str) -> Result<()> {
        let Some(found) = self.existing(to, uid).await? else {
            return Ok(());
        };
        let incoming = acloud_ical::parse(data)?;
        let mut copy = acloud_ical::parse(&found.object.data)?;
        if organizer_key(&copy) != organizer_key(&incoming) {
            return Err(Error::Forbidden);
        }
        let sequence = master(&incoming)
            .ok()
            .and_then(|head| head.get("SEQUENCE").map(|prop| prop.value.clone()))
            .unwrap_or_else(|| "0".to_owned());
        for node in copy.nodes_mut().filter(|node| node.name == "VEVENT") {
            node.replace(Prop::new("STATUS", &[], "CANCELLED"));
            node.replace(Prop::new("SEQUENCE", &[], &sequence));
        }
        let text = copy.render();
        self.put_for(to, &found.collection_uri, &found.object.uri, text.clone())
            .await?;
        self.store_message(to, "CANCEL", uid, &itip("CANCEL", &text))
            .await
    }

    async fn deliver_reply(
        &self,
        boss: i64,
        from_keys: &[String],
        uid: &str,
        status: &str,
    ) -> Result<()> {
        let Some(found) = self.existing(boss, uid).await? else {
            return Ok(());
        };
        let owner = self.user_by_id(boss).await?;
        let mut root = acloud_ical::parse(&found.object.data)?;
        if !organizer_key(&root).is_some_and(|key| keys_of_user(&owner).contains(&key)) {
            return Err(Error::Forbidden);
        }
        let mut touched = false;
        for node in root.nodes_mut().filter(|node| node.name == "VEVENT") {
            node.map_props(|prop| {
                if prop.name != "ATTENDEE"
                    || !key_of(&prop.value).is_some_and(|key| from_keys.contains(&key))
                {
                    return None;
                }
                touched = true;
                Some(
                    prop.clone()
                        .with_param("PARTSTAT", status)
                        .without_param("RSVP"),
                )
            });
        }
        if !touched {
            return Ok(());
        }
        let text = root.render();
        self.put_for(boss, &found.collection_uri, &found.object.uri, text.clone())
            .await?;
        self.store_message(boss, "REPLY", uid, &itip("REPLY", &text))
            .await
    }

    pub async fn deliver(&self, prepared: &Prepared) -> usize {
        let mut failures = 0;
        for delivery in &prepared.deliveries {
            let result = match delivery {
                Delivery::Request { to, uid, data, .. } => {
                    self.deliver_request(*to, uid, data).await
                }
                Delivery::Cancel { to, uid, data, .. } => self.deliver_cancel(*to, uid, data).await,
                Delivery::Reply {
                    organizer,
                    from_keys,
                    uid,
                    status,
                    ..
                } => self.deliver_reply(*organizer, from_keys, uid, status).await,
            };
            match result {
                Ok(()) => self.announce(delivery).await,
                Err(error) => {
                    failures += 1;
                    tracing::warn!(%error, "a scheduling message was not delivered");
                }
            }
        }
        failures
    }
}

fn carry_personal(current: &Node, incoming: &mut Node) {
    let Ok(old_head) = master(current) else {
        return;
    };
    let alarms: Vec<Node> = old_head
        .nodes()
        .filter(|child| child.name == "VALARM")
        .cloned()
        .collect();
    let transparency = old_head.get("TRANSP").cloned();
    for node in incoming
        .nodes_mut()
        .filter(|node| node.name == "VEVENT" && node.get("RECURRENCE-ID").is_none())
    {
        for alarm in &alarms {
            node.items.push(Item::Node(alarm.clone()));
        }
        if let Some(prop) = &transparency {
            node.replace(prop.clone());
        }
    }
}
