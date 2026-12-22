use std::time::{Duration, Instant};

use crate::common::*;
use acloud_core::calendar::{
    EventFields, Participant, ParticipantKind, ParticipantRole, ParticipationStatus,
};
use acloud_core::files::Permissions;
use acloud_core::home::{DayName, Reader, Waiting};
use acloud_core::secret::unix_now;
use sqlx::PgPool;

const FILES: i64 = 10_000;
const EVENTS: i64 = 1_000;
const BUDGET: Duration = Duration::from_millis(50);

fn at(offset_seconds: i64) -> String {
    chrono::DateTime::from_timestamp(unix_now() + offset_seconds, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

fn event(title: &str, offset_seconds: i64) -> EventFields {
    let mut fields = EventFields::blank(&at(offset_seconds));
    fields.title = title.to_owned();
    fields
}

fn reader(id: i64, is_admin: bool) -> Reader<'static> {
    Reader {
        id,
        is_admin,
        time_zone: None,
    }
}

async fn seed_files(w: &World, user: i64, root: i64) {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'file-' || g, FALSE, 100, 'text/plain', repeat('a', 64), fresh_etag(), $4 - g, $4
         FROM generate_series(1, $3) AS g",
    )
    .bind(user)
    .bind(root)
    .bind(FILES)
    .bind(unix_now())
    .execute(&w.db)
    .await
    .unwrap();
}

#[sqlx::test]
async fn the_start_page_reads_ten_thousand_files_and_a_thousand_events_within_the_budget(
    db: PgPool,
) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    seed_files(&w, ann, root).await;
    for index in 0..EVENTS {
        let offset = 3_600 + index * 3_000;
        w.cloud
            .calendars
            .create(
                ann,
                "personal",
                &event(&format!("event {index}"), offset),
                &[],
            )
            .await
            .unwrap();
    }

    let mut best = Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let parts = w.cloud.home.read(reader(ann, true)).await;
        best = best.min(started.elapsed());
        assert!(parts.events.is_some() && parts.waiting.is_some());
        assert_eq!(parts.recent.as_ref().map(Vec::len), Some(8));
        assert!(parts.notes.is_some());
    }

    assert!(best < BUDGET, "the fastest of five reads took {best:?}");
}

#[sqlx::test]
async fn a_part_that_fails_leaves_the_others_intact(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    w.cloud
        .calendars
        .create(ann, "personal", &event("standup", 600), &[])
        .await
        .unwrap();
    sqlx::query("DROP TABLE backup_runs")
        .execute(&w.db)
        .await
        .unwrap();

    let parts = w.cloud.home.read(reader(ann, true)).await;

    assert!(parts.notes.is_none());
    assert_eq!(
        parts.events.as_ref().map(|events| events.items.len()),
        Some(1)
    );
    assert!(parts.waiting.is_some() && parts.recent.is_some());
}

#[sqlx::test]
async fn events_invitations_shares_notices_and_storage_wait_in_order(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    sqlx::query("UPDATE users SET email = 'ann@example.test' WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let root = root_id(&w, bob).await;
    let docs = dir(&w, bob, root, "docs").await.node.id;
    share_with(&w, bob, docs, ann, Permissions::VIEWER).await;
    let mut invitation = event("review", 7_200);
    invitation.participants.insert(
        "me".to_owned(),
        Participant {
            name: "Ann".to_owned(),
            email: "ann@example.test".to_owned(),
            roles: vec![ParticipantRole::Attendee],
            participation_status: ParticipationStatus::NeedsAction,
            kind: ParticipantKind::Individual,
        },
    );
    invitation.participants.insert(
        "boss".to_owned(),
        Participant {
            name: "Bob".to_owned(),
            email: "bob@example.test".to_owned(),
            roles: vec![ParticipantRole::Owner],
            participation_status: ParticipationStatus::Accepted,
            kind: ParticipantKind::Individual,
        },
    );
    w.cloud
        .calendars
        .create(ann, "personal", &invitation, &[])
        .await
        .unwrap();
    w.cloud
        .identity
        .notices
        .create(ann, "new_device", "A new device signed in")
        .await
        .unwrap();
    sqlx::query("UPDATE users SET quota_bytes = 100 WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let own_root = root_id(&w, ann).await;
    file(&w, ann, own_root, "big.bin", &"x".repeat(95)).await;

    let parts = w.cloud.home.read(reader(ann, false)).await;
    let waiting = parts.waiting.unwrap();

    assert!(
        matches!(waiting.first(), Some(Waiting::Invitation { organizer, .. }) if organizer == "Bob")
    );
    assert!(
        waiting
            .iter()
            .any(|item| matches!(item, Waiting::Notice { kind, .. } if kind == "new_device"))
    );
    assert!(waiting.iter().any(
        |item| matches!(item, Waiting::Shared { name, by, .. } if name == "docs" && by == "bob")
    ));
    let events = parts.events.unwrap();
    assert!(matches!(events.day, DayName::Today | DayName::Tomorrow));
    assert!(waiting.iter().any(|item| matches!(
        item,
        Waiting::Storage {
            quota_bytes: 100,
            ..
        }
    )));
    assert!(parts.notes.is_none());
}

#[sqlx::test]
async fn administrators_are_told_when_no_backup_is_recent(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;

    let first = w.cloud.home.read(reader(ann, true)).await.notes.unwrap();
    assert_eq!(
        first[0].details.get("days").map(String::as_str),
        Some("never")
    );

    sqlx::query("INSERT INTO backup_runs (finished_at, blob_count, blob_bytes) VALUES ($1, 0, 0)")
        .bind(unix_now() - 9 * 86_400)
        .execute(&w.db)
        .await
        .unwrap();
    let old = w.cloud.home.read(reader(ann, true)).await.notes.unwrap();
    assert_eq!(old[0].details.get("days").map(String::as_str), Some("9"));

    sqlx::query("INSERT INTO backup_runs (finished_at, blob_count, blob_bytes) VALUES ($1, 0, 0)")
        .bind(unix_now())
        .execute(&w.db)
        .await
        .unwrap();
    assert!(
        w.cloud
            .home
            .read(reader(ann, true))
            .await
            .notes
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn the_start_page_choice_is_kept_and_checked(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;

    assert_eq!(w.cloud.home.start_page(ann).await.unwrap(), "home");
    w.cloud.home.set_start_page(ann, "files").await.unwrap();
    assert_eq!(w.cloud.home.start_page(ann).await.unwrap(), "files");
    assert!(w.cloud.home.set_start_page(ann, "mail").await.is_err());
}

#[sqlx::test]
async fn today_shows_one_finished_event_the_rest_of_the_day_and_the_first_of_tomorrow(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let noon: i64 = 1_907_755_200;
    let day = |text: &str| EventFields {
        title: text.to_owned(),
        ..EventFields::blank(text)
    };
    for (title, start) in [
        ("early", "2030-06-15T07:00:00"),
        ("morning", "2030-06-15T09:00:00"),
        ("lunch", "2030-06-15T12:30:00"),
        ("evening", "2030-06-15T18:00:00"),
        ("tomorrow first", "2030-06-16T08:00:00"),
        ("tomorrow second", "2030-06-16T10:00:00"),
    ] {
        let mut fields = day(start);
        fields.title = title.to_owned();
        w.cloud
            .calendars
            .create(ann, "personal", &fields, &[])
            .await
            .unwrap();
    }

    let parts = w.cloud.home.read_at(reader(ann, false), noon).await;
    let events = parts.events.unwrap();
    let titles: Vec<&str> = events
        .items
        .iter()
        .map(|item| item.title.as_str())
        .collect();

    assert_eq!(events.day, DayName::Today);
    assert_eq!(titles, ["morning", "lunch", "evening"]);
    assert_eq!(
        events
            .items
            .iter()
            .map(|item| item.finished)
            .collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(
        events.tomorrow.map(|item| item.title),
        Some("tomorrow first".to_owned())
    );
}

#[sqlx::test]
async fn a_stuck_part_is_left_out_and_the_others_still_arrive(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let mut blocker = w.db.begin().await.unwrap();
    sqlx::query("LOCK TABLE backup_runs IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();

    let home = w.cloud.home.clone().with_patience(Duration::from_secs(3));
    let parts = home.read(reader(ann, true)).await;

    assert!(parts.notes.is_none());
    assert!(parts.events.is_some());
    assert!(parts.recent.is_some());
}
