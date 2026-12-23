use acloud_core::Cloud;
use acloud_core::capabilities::{Appended, LiveRooms, Room};
use sqlx::PgPool;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn room(id: &str) -> Room {
    Room {
        tenant: "default".to_owned(),
        plugin: "notes".to_owned(),
        kind: "page".to_owned(),
        id: id.to_owned(),
    }
}

fn rooms(db: &PgPool, dir: &tempfile::TempDir) -> Result<LiveRooms, acloud_core::Error> {
    Ok(Cloud::with_pool(db.clone(), dir.path())?.live_rooms)
}

fn ops(all: &[&str]) -> Vec<String> {
    all.iter().map(|op| (*op).to_owned()).collect()
}

async fn texts(
    rooms: &LiveRooms,
    at: &Room,
    after: i64,
) -> Result<Vec<String>, acloud_core::Error> {
    let found = rooms.ops_after(at, after).await?;
    Ok(found.into_iter().map(|op| op.data).collect())
}

#[sqlx::test]
async fn operations_are_ordered_and_a_late_writer_is_told_so(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir)?, room("1"));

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

#[sqlx::test]
async fn a_faulty_snapshot_can_be_taken_back(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir)?, room("1"));
    assert!(rooms.seed(&at, 1, "start").await?);
    assert!(!rooms.seed(&at, 2, "other").await?);
    rooms.append(&at, 1, "a", 0, &ops(&["x", "y"])).await?;

    assert!(!rooms.snapshot(&at, 1, 3, "ahead").await?);
    assert!(rooms.snapshot(&at, 1, 1, "good").await?);
    assert!(!rooms.snapshot(&at, 2, 1, "same version").await?);
    assert!(rooms.snapshot(&at, 2, 2, "broken").await?);

    let late = rooms.backlog(&at, None).await?;
    assert_eq!(late.snapshot, Some((2, Some("broken".to_owned()))));
    assert!(late.ops.is_empty());
    assert_eq!(rooms.read(&at).await?.snapshot_by, Some(2));

    assert!(rooms.revert(&at).await?);
    let back = rooms.backlog(&at, None).await?;
    assert_eq!(back.snapshot, Some((0, Some("start".to_owned()))));
    assert_eq!(back.ops.len(), 2);
    Ok(())
}

#[sqlx::test]
async fn joining_late_gets_only_what_is_missing(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir)?, room("1"));
    rooms.append(&at, 1, "a", 0, &ops(&["x", "y", "z"])).await?;
    rooms.snapshot(&at, 1, 2, "xy").await?;

    let near = rooms.backlog(&at, Some(2)).await?;
    let far = rooms.backlog(&at, Some(1)).await?;

    assert_eq!((near.version, near.snapshot, near.ops.len()), (3, None, 1));
    assert_eq!(far.snapshot, Some((2, Some("xy".to_owned()))));
    assert_eq!(far.ops.len(), 1);
    Ok(())
}

#[sqlx::test]
async fn members_are_named_and_leave_with_their_stream(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir)?, room("1"));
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
