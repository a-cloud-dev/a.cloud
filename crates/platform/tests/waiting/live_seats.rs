use acloud_platform::LiveRooms;
use sqlx::PgPool;

use crate::live_rooms::{room, rooms};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

async fn seats(
    servers: [&LiveRooms; 2],
    person: i64,
    count: usize,
    stream: impl Fn(usize) -> String,
) -> TestResult<(usize, usize)> {
    let asked = (0..count).map(|number| {
        let (rooms, stream) = (servers[number % 2].clone(), stream(number));
        tokio::spawn(async move {
            let at = room(&format!("{person}-{number}"));
            rooms.join(&at, &stream, person, "code").await
        })
    });
    let asked: Vec<_> = asked.collect();
    let (mut seated, mut refused) = (0, 0);
    for one in asked {
        match one.await? {
            Ok(_) => seated += 1,
            Err(acloud_base::Error::RoomsFull) => refused += 1,
            Err(other) => return Err(other.into()),
        }
    }
    Ok((seated, refused))
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_person_gets_no_more_seats_than_allowed_over_two_servers_at_once(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (one, other) = (rooms(&db, &dir).await?, rooms(&db, &dir).await?);

    let many = seats([&one, &other], 1, 300, |number| format!("s{}", number % 30)).await?;
    let another = seats([&one, &other], 2, 1, |_| "t".to_owned()).await?;

    assert_eq!(many, (256, 44));
    assert_eq!(another, (1, 0));
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_stream_gets_no_more_seats_than_allowed_at_once(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (one, other) = (rooms(&db, &dir).await?, rooms(&db, &dir).await?);

    let many = seats([&one, &other], 1, 40, |_| "tab".to_owned()).await?;

    assert_eq!(many, (32, 8));
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_room_gets_no_more_members_than_allowed_at_once(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let rooms = rooms(&db, &dir).await?;
    let asked = (0..110).map(|person| {
        let rooms = rooms.clone();
        let stream = format!("tab {person}");
        tokio::spawn(async move { rooms.join(&room("1"), &stream, person, "code").await })
    });
    let mut seated = 0;
    for one in asked.collect::<Vec<_>>() {
        seated += usize::from(one.await?.is_ok());
    }

    assert_eq!(seated, 100);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_seats_of_a_server_that_died_stop_counting(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let rooms = rooms(&db, &dir).await?;
    let full = seats([&rooms, &rooms], 1, 256, |number| {
        format!("s{}", number % 30)
    })
    .await?;
    assert_eq!(full, (256, 0));
    let refused = rooms.join(&room("one more"), "new", 1, "code").await;
    assert!(matches!(refused, Err(acloud_base::Error::RoomsFull)));

    sqlx::query("UPDATE plugin_live_members SET seen_at = seen_at - 46")
        .execute(&db)
        .await?;

    rooms.join(&room("one more"), "new", 1, "code").await?;
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn one_person_cannot_fill_a_room_and_a_seat_left_is_free_again(db: PgPool) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    let mut seated = Vec::new();
    for number in 0..8 {
        let stream = format!("tab {number}");
        seated.push(rooms.join(&at, &stream, 1, "code").await?);
    }

    let ninth = rooms.join(&at, "one more", 1, "code").await;

    assert!(matches!(ninth, Err(acloud_base::Error::RoomsFull)));
    rooms.join(&at, "tab", 2, "code").await?;
    rooms.leave(&seated[0], 1).await?;
    rooms.join(&at, "one more", 1, "code").await?;
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_seat_whose_line_broke_is_gone_for_the_others_but_still_brings_its_last_words(
    db: PgPool,
) -> TestResult {
    let dir = tempfile::tempdir()?;
    let (rooms, at) = (rooms(&db, &dir).await?, room("1"));
    let broken = rooms.join(&at, "tab", 1, "code").await?;
    let left = rooms.join(&at, "other", 1, "code").await?;

    rooms.drop_stream("tab").await?;
    rooms.leave(&left, 1).await?;

    assert!(rooms.roster(&at).await?.is_empty());
    assert!(!rooms.seen(&broken).await?);
    assert!(!rooms.presence(&at, &broken, "{}").await?);
    assert!(rooms.member(&broken).await?.is_none());
    let held = rooms.writer(&broken).await?.ok_or("the seat")?;
    assert_eq!((held.person, held.room), (1, at.clone()));
    assert!(rooms.writer(&left).await?.is_none());
    let (seated, _) = seats([&rooms, &rooms], 1, 256, |number| {
        format!("s{}", number % 30)
    })
    .await?;
    assert_eq!(seated, 256);

    sqlx::query("UPDATE plugin_live_members SET left_at = left_at - 11")
        .execute(&db)
        .await?;
    assert!(rooms.writer(&broken).await?.is_none());
    Ok(())
}
