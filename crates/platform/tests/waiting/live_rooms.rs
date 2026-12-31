use acloud_core::iam::By;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::plans::{Work, work_so_far};
use acloud_core::testing::plugin_fill::installed_stub;
use acloud_platform::{Appended, LiveFeeds, LiveRooms, Room, RoomEvent};
use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use sqlx::{ConnectOptions, PgPool};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(crate) fn room(id: &str) -> Room {
    Room {
        tenant: "default".to_owned(),
        plugin: "notes".to_owned(),
        kind: "page".to_owned(),
        id: id.to_owned(),
    }
}

pub(crate) async fn rooms(
    db: &PgPool,
    dir: &tempfile::TempDir,
) -> Result<LiveRooms, acloud_base::Error> {
    installed_stub(db, "notes").await?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    Ok(LiveFeeds::new(&cloud).rooms)
}

fn ops(all: &[&str]) -> Vec<String> {
    all.iter().map(|op| (*op).to_owned()).collect()
}

async fn texts(
    rooms: &LiveRooms,
    at: &Room,
    after: i64,
) -> Result<Vec<String>, acloud_base::Error> {
    let found = rooms.ops_after(at, after).await?;
    Ok(found.into_iter().map(|op| op.data).collect())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn operations_are_ordered_and_a_late_writer_is_told_so(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));

    let first = rooms.append(&at, 1, "a", 0, &ops(&["x", "y"])).await?;
    let late = rooms.append(&at, 2, "b", 0, &ops(&["z"])).await?;
    let again = rooms.append(&at, 1, "a", 0, &ops(&["x", "y"])).await?;
    let second = rooms.append(&at, 2, "b", 2, &ops(&["z"])).await?;

    assert_eq!(first, Appended::Stored { version: 2 });
    assert_eq!(late, Appended::Behind { version: 2 });
    assert_eq!(again, Appended::Stored { version: 2 });
    assert_eq!(second, Appended::Stored { version: 3 });
    assert_eq!(texts(&rooms, &at, 0).await?, ["x", "y", "z"]);
    assert_eq!(texts(&rooms, &at, 2).await?, ["z"]);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_faulty_snapshot_can_be_taken_back(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    assert!(rooms.seed(&at, 1, "start").await?);
    assert!(!rooms.seed(&at, 2, "other").await?);
    rooms.append(&at, 1, "a", 1, &ops(&["x", "y"])).await?;

    assert!(!rooms.snapshot(&at, 1, 4, "ahead").await?);
    assert!(rooms.snapshot(&at, 1, 2, "good").await?);
    assert!(!rooms.snapshot(&at, 2, 2, "same version").await?);
    assert!(rooms.snapshot(&at, 2, 3, "broken").await?);

    let late = rooms.backlog(&at, None).await?;
    assert_eq!(late.snapshot, Some((3, Some("broken".to_owned()))));
    assert!(late.ops.is_empty());
    assert_eq!(rooms.read(&at).await?.snapshot_by, Some(2));

    assert!(rooms.revert(&at).await?);
    let back = rooms.backlog(&at, None).await?;
    assert_eq!(back.snapshot, Some((1, Some("start".to_owned()))));
    assert_eq!(back.ops.len(), 2);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn what_the_last_snapshot_holds_is_forgotten_after_a_day(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    rooms.append(&at, 1, "a", 0, &ops(&["picture"])).await?;
    assert!(rooms.snapshot(&at, 1, 1, "with the picture").await?);
    rooms.append(&at, 1, "b", 1, &ops(&["cut"])).await?;
    assert!(rooms.snapshot(&at, 1, 2, "without it").await?);
    rooms.append(&at, 1, "c", 2, &ops(&["later"])).await?;
    let now = acloud_base::secret::unix_now();

    assert_eq!(rooms.forget_outlived(now).await?, 0);
    assert_eq!(texts(&rooms, &at, 0).await?.len(), 3);

    let (a_day_on, twice) = (now + 24 * 3600 + 5, now + 24 * 3600 + 6);
    assert_eq!(rooms.forget_outlived(a_day_on).await?, 1);
    assert_eq!(rooms.forget_outlived(twice).await?, 0);

    assert_eq!(texts(&rooms, &at, 0).await?, ["later"]);
    let whole = rooms.backlog(&at, None).await?;
    assert_eq!(whole.version, 3);
    assert_eq!(whole.snapshot, Some((2, Some("without it".to_owned()))));
    assert!(!rooms.revert(&at).await?);
    let counted: (i64, i64, i64, Option<String>) =
        sqlx::query_as("SELECT log_ops, op_bytes, bytes, previous FROM plugin_live_documents")
            .fetch_one(&db)
            .await?;
    let bytes = i64::try_from("later".len() + "without it".len())?;
    assert_eq!(counted, (1, 5, bytes, None));
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn who_typed_on_the_empty_state_is_behind_a_seed(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    assert!(rooms.seed(&at, 1, "start").await?);

    let typed = rooms.append(&at, 2, "a", 0, &ops(&["x"])).await?;
    let caught = rooms.backlog(&at, Some(0)).await?;

    assert_eq!(typed, Appended::Behind { version: 1 });
    assert_eq!(caught.snapshot, Some((1, Some("start".to_owned()))));
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_return_after_clearing_gets_the_whole_state(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    rooms.append(&at, 1, "a", 0, &ops(&["x", "y", "z"])).await?;
    rooms.clear(&at).await?;

    let emptied = rooms.backlog(&at, Some(3)).await?;
    let version = emptied.version;
    rooms
        .append(&at, 2, "b", version, &ops(&["n", "o", "p"]))
        .await?;
    let later = rooms.backlog(&at, Some(2)).await?;
    let ahead = rooms.backlog(&at, Some(500)).await?;

    assert!(version > 3);
    assert_eq!(emptied.snapshot, Some((version, None)));
    assert_eq!(later.snapshot, Some((version, None)));
    assert_eq!(later.ops.len(), 3);
    assert_eq!(ahead.snapshot, Some((version, None)));
    assert_eq!(rooms.ops_after(&at, version).await?[0].batch, "b");
    Ok(())
}

async fn blocks_of_typing(
    db: &PgPool,
    rooms: &LiveRooms,
    at: &Room,
) -> Result<i64, Box<dyn std::error::Error>> {
    let url = db.connect_options().to_url_lossy().to_string();
    let before = work_so_far(&url).await?;
    for turn in 0..40 {
        let version = rooms.read(at).await?.version;
        let batch = format!("turn{turn}");
        rooms
            .append(at, 1, &batch, version, &ops(&["typed"]))
            .await?;
    }
    let after = work_so_far(&url).await?;
    let blocks = |work: &Work| work.blocks.values().sum::<i64>();
    Ok(blocks(&after) - blocks(&before))
}

const FILL_OPS: &str = "INSERT INTO plugin_live_ops
    (tenant, plugin_id, kind, resource_id, seq, person, batch, data)
    SELECT 'default', 'notes', 'page', 'full', n, 1, 'old' || n, 'earlier operation'
    FROM generate_series(1, 100000) n";
const FILL_BLOBS: &str = "INSERT INTO plugin_blobs
    (id, tenant, plugin_id, blob, name, media_type, size, is_kept, created_at)
    SELECT 'b' || n, 'default', 'notes', repeat('a', 64), 'kept', 'text/plain', 10, true, 0
    FROM generate_series(1, 100000) n";

#[sqlx::test(migrations = "../core/migrations")]
async fn typing_costs_the_same_in_a_full_store(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let rooms = rooms(&db, &dir).await?;
    let empty = blocks_of_typing(&db, &rooms, &room("empty")).await?;
    sqlx::query(
        "INSERT INTO plugin_live_documents
         (tenant, plugin_id, kind, resource_id, version, snapshot_version, op_bytes, bytes)
         VALUES ('default', 'notes', 'page', 'full', 100000, 100000, 1700000, 1700000)",
    )
    .execute(&db)
    .await?;
    for fill in [FILL_OPS, FILL_BLOBS] {
        sqlx::query(fill).execute(&db).await?;
    }
    sqlx::query("ANALYZE plugin_live_ops, plugin_blobs")
        .execute(&db)
        .await?;

    let full = blocks_of_typing(&db, &rooms, &room("full")).await?;

    assert!(empty > 0 && full < empty * 3, "{empty} {full} blocks");
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn joining_late_gets_only_what_is_missing(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    rooms.append(&at, 1, "a", 0, &ops(&["x", "y", "z"])).await?;
    rooms.snapshot(&at, 1, 2, "xy").await?;

    let near = rooms.backlog(&at, Some(2)).await?;
    let far = rooms.backlog(&at, Some(1)).await?;

    assert_eq!((near.version, near.snapshot, near.ops.len()), (3, None, 1));
    assert_eq!(far.snapshot, Some((2, Some("xy".to_owned()))));
    assert_eq!(far.ops.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn members_are_named_and_leave_with_their_stream(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    let person: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at)
         VALUES ('pia', 'Pia Nord', 'x', 0) RETURNING id",
    )
    .fetch_one(&db)
    .await?;

    let member = rooms.join(&at, "tab", person, "digest").await?;
    assert!(rooms.presence(&at, &member, "{\"at\":3}").await?);
    let roster = rooms.roster(&at).await?;
    assert_eq!(roster[0].name, "Pia Nord");
    assert_eq!(roster[0].state.as_deref(), Some("{\"at\":3}"));
    let held = rooms.member(&member).await?.ok_or("a member")?;
    assert_eq!((held.person, held.room), (person, at.clone()));

    rooms.drop_stream("tab").await?;
    assert!(rooms.roster(&at).await?.is_empty());
    assert!(!rooms.presence(&at, &member, "{}").await?);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_member_nobody_keeps_is_dropped_and_the_others_hear_of_it(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    let person: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at)
         VALUES ('pia', 'Pia Nord', 'x', 0) RETURNING id",
    )
    .fetch_one(&db)
    .await?;
    let lost = rooms.join(&at, "lost", person, "digest").await?;
    let kept = rooms.join(&at, "tab", person, "digest").await?;
    sqlx::query("UPDATE plugin_live_members SET seen_at = seen_at - 60")
        .execute(&db)
        .await?;
    assert!(rooms.seen(&kept).await?);
    assert!(!rooms.seen("nobody").await?);
    let mut notices = rooms.follow().await?;

    rooms.expire().await?;

    let roster = rooms.roster(&at).await?;
    assert_eq!(roster.len(), 1);
    assert_eq!(roster[0].member, kept);
    let heard = tokio::time::timeout(std::time::Duration::from_secs(5), notices.recv()).await??;
    let left = RoomEvent::Left { member: lost };
    assert_eq!(heard.ok_or("a notice")?.event, left);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn who_hears_of_changed_rights_no_longer_goes_by_the_old_zones(db: PgPool) -> TestResult {
    let (dir, other_dir) = (tempfile::tempdir()?, tempfile::tempdir()?);
    let here = Cloud::with_pool(db.clone(), dir.path())?;
    let elsewhere = Cloud::with_pool(db.clone(), other_dir.path())?;
    let mut rights = LiveFeeds::new(&here)
        .rooms
        .follow_rights(&here.iam, &here.access)
        .await?;
    assert!(here.access.snapshot().await?.policies.is_empty());

    let only_admins = ExposurePolicy {
        target_kind: TargetKind::Plugin,
        target_id: "notes".to_owned(),
        min_zone_id: "admin".to_owned(),
        outside_ui: OutsideUi::Hide,
        mask_metadata: false,
        allow_cross_zone_write_only: false,
    };
    elsewhere
        .access
        .save_policies(&By::System("test"), &[only_admins])
        .await?;
    tokio::time::timeout(Duration::from_secs(20), rights.recv()).await??;

    assert_eq!(here.access.snapshot().await?.policies.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn typing_into_an_existing_document_does_not_ask_whether_the_app_is_installed(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    rooms.append(&at, 1, "a", 0, &ops(&["x"])).await?;
    sqlx::query("DELETE FROM plugins WHERE id = 'notes'")
        .execute(&db)
        .await?;

    let typed = rooms.append(&at, 1, "b", 1, &ops(&["y"])).await;

    assert!(typed.is_ok(), "{:?}", typed.err());
    Ok(())
}
