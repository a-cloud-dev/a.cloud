use std::collections::BTreeMap;

use super::model::Occurrence;
use super::range;
use super::read::{alert_minutes, master};
use super::service::Calendars;
use crate::Result;
use crate::notifications::NewNotification;
use crate::secret::unix_now;

const AHEAD_SECONDS: i64 = 86_400;
const LATE_SECONDS: i64 = 600;
const KEEP_SECONDS: i64 = 2 * 86_400;
const MAX_OBJECTS: i64 = 2_000;
const MAX_OCCURRENCES: usize = 200;

#[derive(sqlx::FromRow)]
struct Candidate {
    uid: String,
    data: String,
    owner_id: i64,
}

fn alarms_of(data: &str) -> Option<(String, Vec<u32>)> {
    let root = acloud_ical::parse(data).ok()?;
    let head = master(&root).ok()?;
    let minutes: Vec<u32> = head
        .nodes()
        .filter(|child| child.name == "VALARM")
        .filter_map(alert_minutes)
        .collect();
    Some((head.text("SUMMARY").unwrap_or_default(), minutes))
}

fn due(found: &[Occurrence], minutes: u32, now: i64) -> Vec<i64> {
    found
        .iter()
        .map(|item| item.start_ms / 1000)
        .filter(|start| {
            let fire = start - i64::from(minutes) * 60;
            fire <= now && fire > now - LATE_SECONDS && *start > now
        })
        .collect()
}

impl Calendars {
    pub async fn remind_due(&self) -> Result<u64> {
        let now = unix_now();
        let pool = self.collections.pool();
        let candidates: Vec<Candidate> = sqlx::query_as(
            "SELECT o.uid, o.data, c.owner_id FROM dav_objects o \
             JOIN dav_collections c ON c.id = o.collection_id \
             WHERE c.kind = 'calendar' AND o.component = 'VEVENT' \
               AND o.data LIKE '%BEGIN:VALARM%' \
               AND NOT EXISTS (SELECT 1 FROM calendar_subscriptions s WHERE s.collection_id = c.id) \
               AND ((o.is_recurring AND (o.last_end IS NULL OR o.last_end >= $1)) \
                    OR (o.first_start >= $1 AND o.first_start <= $2)) \
             LIMIT $3",
        )
        .bind(now)
        .bind(now + AHEAD_SECONDS)
        .bind(MAX_OBJECTS)
        .fetch_all(pool)
        .await?;
        let mut sent = 0;
        for candidate in &candidates {
            sent += self.remind_object(candidate, now).await?;
        }
        sqlx::query("DELETE FROM calendar_reminders_sent WHERE starts_at < $1")
            .bind(now - KEEP_SECONDS)
            .execute(pool)
            .await?;
        Ok(sent)
    }

    async fn remind_object(&self, candidate: &Candidate, now: i64) -> Result<u64> {
        let Some((title, alarms)) = alarms_of(&candidate.data) else {
            return Ok(0);
        };
        let Ok(root) = acloud_ical::parse(&candidate.data) else {
            return Ok(0);
        };
        let found = range::occurrences(
            &root,
            &candidate.data,
            &candidate.uid,
            now,
            now + AHEAD_SECONDS * 2,
            MAX_OCCURRENCES,
        )?;
        let mut sent = 0;
        for minutes in alarms {
            for start in due(&found.occurrences, minutes, now) {
                let fresh = sqlx::query(
                    "INSERT INTO calendar_reminders_sent (user_id, uid, starts_at, minutes) \
                     VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
                )
                .bind(candidate.owner_id)
                .bind(&candidate.uid)
                .bind(start)
                .bind(i32::try_from(minutes).unwrap_or(0))
                .execute(self.collections.pool())
                .await?
                .rows_affected();
                if fresh == 1 {
                    self.push_reminder(candidate.owner_id, &candidate.uid, &title, start)
                        .await;
                    sent += 1;
                }
            }
        }
        Ok(sent)
    }

    async fn push_reminder(&self, user: i64, uid: &str, title: &str, start: i64) {
        let day = chrono::DateTime::from_timestamp(start, 0)
            .map(|moment| moment.format("%Y-%m-%d").to_string());
        let href = super::schedule::link(uid, day.as_deref());
        let details = BTreeMap::from([
            ("title".to_owned(), title.to_owned()),
            ("start".to_owned(), start.to_string()),
        ]);
        let pushed = self
            .notifications
            .push(
                user,
                NewNotification {
                    app: "calendar",
                    kind: "reminder",
                    title: &format!("Reminder: {title}"),
                    details,
                    href: Some(&href),
                },
            )
            .await;
        if let Err(error) = pushed {
            tracing::warn!(%error, "a calendar reminder was not stored");
        }
    }
}
