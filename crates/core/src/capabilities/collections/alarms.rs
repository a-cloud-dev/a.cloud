use std::collections::HashMap;

use super::ringing::{LATE, MAX_LEAD, Ring, Schedule, schedule};
use super::{Capabilities, CapabilityResult};
use crate::calendar::Visibility;
use crate::capabilities::{Delivery, Work};
use crate::collections::Role;

const LISTENING: &str = include_str!("../../../sql/port/alarms/listening.sql");
const DUE: &str = include_str!("../../../sql/port/alarms/due.sql");
const PEOPLE: &str = include_str!("../../../sql/port/alarms/people.sql");
const ACTIVE: &str = include_str!("../../../sql/port/alarms/active.sql");
const OBJECT: &str = include_str!("../../../sql/port/alarms/object.sql");
const RAISE: &str = include_str!("../../../sql/port/alarms/raise.sql");
const FORGET: &str = "DELETE FROM collection_alarms_sent WHERE starts_at < $1";
const AGAIN: &str =
    "UPDATE collection_alarm_due SET due_at = $3 WHERE object_id = $1 AND revision = $2";
const OVER: &str = "DELETE FROM collection_alarm_due WHERE object_id = $1 AND revision = $2";
const DROP_WORK: &str = "DELETE FROM plugin_work WHERE id = $1";

const KEEP: i64 = MAX_LEAD + 2 * 86_400;
const BATCH: i64 = 200;

#[derive(sqlx::FromRow)]
struct DueEvent {
    object_id: i64,
    revision: i64,
    collection_id: i64,
    uid: String,
    data: String,
    title: String,
    class: String,
    last_end: Option<i64>,
    is_recurring: bool,
}

type Allowed = HashMap<(i64, i64, String), bool>;

impl DueEvent {
    fn goes_on(&self, now: i64) -> bool {
        match self.last_end {
            Some(end) => end >= now - LATE,
            None => self.is_recurring,
        }
    }
}

impl Capabilities {
    pub async fn raise_alarms(&self, now: i64) -> CapabilityResult<u64> {
        let listening: bool = sqlx::query_scalar(LISTENING).fetch_one(&self.db).await?;
        if !listening {
            return Ok(0);
        }
        sqlx::query(FORGET)
            .bind(now - KEEP)
            .execute(&self.db)
            .await?;
        let mut raised = 0;
        let mut allowed = Allowed::new();
        loop {
            let batch: Vec<DueEvent> = sqlx::query_as(DUE)
                .bind(now)
                .bind(BATCH)
                .fetch_all(&self.db)
                .await?;
            for event in &batch {
                raised += self.raise_one(event, now, &mut allowed).await?;
            }
            if batch.len() < usize::try_from(BATCH).unwrap_or(usize::MAX) {
                return Ok(raised);
            }
        }
    }

    async fn raise_one(
        &self,
        event: &DueEvent,
        now: i64,
        allowed: &mut Allowed,
    ) -> CapabilityResult<u64> {
        let Schedule { ringing, next } = schedule(&event.data, now);
        let raised = self.raise_rings(event, &ringing, allowed).await?;
        let later = next.or_else(|| event.goes_on(now).then_some(now + MAX_LEAD));
        let statement = match later {
            Some(at) => sqlx::query(AGAIN)
                .bind(event.object_id)
                .bind(event.revision)
                .bind(at.min(now + MAX_LEAD)),
            None => sqlx::query(OVER).bind(event.object_id).bind(event.revision),
        };
        statement.execute(&self.db).await?;
        Ok(raised)
    }

    async fn raise_rings(
        &self,
        event: &DueEvent,
        rings: &[Ring],
        allowed: &mut Allowed,
    ) -> CapabilityResult<u64> {
        if rings.is_empty() {
            return Ok(0);
        }
        let people: Vec<i64> = sqlx::query_scalar(PEOPLE)
            .bind(event.collection_id)
            .fetch_all(&self.db)
            .await?;
        let mut raised = 0;
        for person in people {
            let key = (person, event.collection_id, event.class.clone());
            let may = match allowed.get(&key) {
                Some(may) => *may,
                None => {
                    self.may_remind(person, event.collection_id, &event.class)
                        .await?
                }
            };
            allowed.insert(key, may);
            for ring in rings.iter().filter(|_| may) {
                raised += sqlx::query(RAISE)
                    .bind(person)
                    .bind(event.collection_id)
                    .bind(&event.uid)
                    .bind(ring.start)
                    .bind(ring.minutes)
                    .bind(&event.title)
                    .bind(ring.fires)
                    .execute(&self.db)
                    .await?
                    .rows_affected();
            }
        }
        Ok(raised)
    }

    async fn may_remind(
        &self,
        person: i64,
        collection: i64,
        class: &str,
    ) -> CapabilityResult<bool> {
        let is_active: bool = sqlx::query_scalar(ACTIVE)
            .bind(person)
            .fetch_one(&self.db)
            .await?;
        if !is_active {
            return Ok(false);
        }
        let held = self.visible(person, Some(&[collection]), None).await?;
        Ok(held.first().is_some_and(|one| {
            let is_private_of_another = class == "PRIVATE" && one.role != Role::Owner;
            matches!(one.role, Role::Edit | Role::Manage | Role::Owner)
                && !is_private_of_another
                && matches!(one.rule(class), Visibility::Full)
        }))
    }

    pub(crate) async fn keep_wanted_alarms(
        &self,
        found: Vec<Delivery>,
        now: i64,
    ) -> CapabilityResult<Vec<Delivery>> {
        let mut kept = Vec::with_capacity(found.len());
        for delivery in found {
            if self.is_wanted(&delivery, now).await? {
                kept.push(delivery);
            } else {
                sqlx::query(DROP_WORK)
                    .bind(delivery.id)
                    .execute(&self.db)
                    .await?;
            }
        }
        Ok(kept)
    }

    async fn is_wanted(&self, delivery: &Delivery, now: i64) -> CapabilityResult<bool> {
        let Work::Alarm(alarm) = &delivery.work else {
            return Ok(true);
        };
        let (Ok(person), Ok(collection)) = (alarm.person.parse(), alarm.collection.parse::<i64>())
        else {
            return Ok(false);
        };
        if now - alarm.fires > LATE {
            return Ok(false);
        }
        let class: Option<String> = sqlx::query_scalar(OBJECT)
            .bind(collection)
            .bind(&alarm.uid)
            .fetch_optional(&self.db)
            .await?;
        match class {
            Some(class) => self.may_remind(person, collection, &class).await,
            None => Ok(false),
        }
    }
}
