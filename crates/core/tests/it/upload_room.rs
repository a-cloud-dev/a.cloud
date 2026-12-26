use std::io;
use std::path::Path;
use std::time::Duration;

use acloud_base::{Db, Error};
use acloud_files::blobs::Blobs;
use acloud_files::uploads::{Space, Upload, Uploads};
use bytes::Bytes;
use futures_util::{Stream, StreamExt, stream};
use sqlx::PgPool;
use tokio::task::JoinSet;

use crate::common::*;

const PERSON: i64 = 7;
const LIMIT: i64 = 100;
const PIECES: usize = 20;
const HALF: usize = 15;
const WHOLE: i64 = 30;
const UPLOAD: Upload<'static> = Upload {
    person: PERSON,
    name: "u",
};
const UNDECLARED: Space = Space {
    limit: Some(LIMIT),
    declared: None,
};

fn slow() -> impl Stream<Item = io::Result<Bytes>> + Send {
    stream::iter([HALF, HALF]).then(|bytes| async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        Ok(Bytes::from(vec![b'x'; bytes]))
    })
}

fn whole(bytes: usize) -> impl Stream<Item = io::Result<Bytes>> + Send {
    stream::iter([Ok(Bytes::from(vec![b'x'; bytes]))])
}

async fn server(pool: &PgPool, folder: &Path) -> Uploads {
    let db = Db::new(one_connection(pool).await);
    let blobs = Blobs::open(db, folder, None).unwrap();
    Uploads::open(&folder.join("uploads"), blobs).unwrap()
}

async fn stored(uploads: &Uploads) -> i64 {
    let chunks = uploads.chunks(UPLOAD).await.unwrap();
    chunks.iter().map(|chunk| chunk.size).sum()
}

async fn reserved(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(sum(bytes), 0)::bigint FROM upload_reservations")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn until_reserved(pool: &PgPool, is_reached: impl Fn(i64) -> bool) {
    for _ in 0..200 {
        if is_reached(reserved(pool).await) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let left = reserved(pool).await;
    assert!(is_reached(left), "still {left} bytes reserved");
}

fn files_in(folder: &Path) -> usize {
    std::fs::read_dir(folder).unwrap().count()
}

async fn all_at_once(pool: &PgPool, declared: Option<i64>) -> (usize, i64) {
    let dir = tempfile::tempdir().unwrap();
    let servers = [
        server(pool, dir.path()).await,
        server(pool, dir.path()).await,
    ];
    servers[0].begin(UPLOAD).await.unwrap();
    let mut pieces = JoinSet::new();
    for number in 0..PIECES {
        let uploads = servers[number % servers.len()].clone();
        let space = Space {
            limit: Some(LIMIT),
            declared,
        };
        pieces.spawn(async move {
            uploads
                .put_chunk(UPLOAD, &number.to_string(), slow(), space)
                .await
        });
    }
    let mut accepted = 0;
    for piece in pieces.join_all().await {
        match piece {
            Ok(()) => accepted += 1,
            Err(error) => assert!(matches!(error, Error::QuotaExceeded), "{error:?}"),
        }
    }
    assert_eq!(files_in(&dir.path().join("uploads/7/u")), accepted);
    assert_eq!(reserved(pool).await, 0);
    (accepted, stored(&servers[1]).await)
}

#[sqlx::test]
async fn pieces_sent_at_once_over_two_servers_stay_within_the_room(pool: PgPool) {
    let (accepted, bytes) = all_at_once(&pool, Some(WHOLE)).await;
    assert_eq!((accepted, bytes), (3, 3 * WHOLE));

    let (accepted, bytes) = all_at_once(&pool, Some(LIMIT / 2)).await;
    assert_eq!((accepted, bytes), (2, 2 * WHOLE));

    let (_, bytes) = all_at_once(&pool, None).await;
    assert!(bytes <= LIMIT, "{bytes}");
}

#[sqlx::test]
async fn a_broken_piece_gives_its_room_back(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let uploads = server(&pool, dir.path()).await;
    uploads.begin(UPLOAD).await.unwrap();
    let cut = whole(60).chain(stream::iter([Err(io::Error::other("cut"))]));
    assert!(
        uploads
            .put_chunk(UPLOAD, "1", cut, UNDECLARED)
            .await
            .is_err()
    );
    assert_eq!(reserved(&pool).await, 0);

    let left = uploads.clone();
    let endless = whole(60).chain(stream::pending());
    let sending =
        tokio::spawn(async move { left.put_chunk(UPLOAD, "2", endless, UNDECLARED).await });
    until_reserved(&pool, |bytes| bytes >= 60).await;
    let beside = uploads.put_chunk(UPLOAD, "3", whole(80), UNDECLARED).await;
    assert!(matches!(beside, Err(Error::QuotaExceeded)));
    sending.abort();
    until_reserved(&pool, |bytes| bytes == 0).await;

    uploads
        .put_chunk(UPLOAD, "3", whole(80), UNDECLARED)
        .await
        .unwrap();
    assert_eq!(files_in(&dir.path().join("uploads/7/u")), 1);
}

#[sqlx::test]
async fn the_sweep_gives_back_what_a_stopped_server_left(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let uploads = server(&pool, dir.path()).await;
    uploads.begin(UPLOAD).await.unwrap();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO upload_reservations (user_id, upload, bytes, renewed_at)
         VALUES ($1, 'u', 90, 0) RETURNING id",
    )
    .bind(PERSON)
    .fetch_one(&pool)
    .await
    .unwrap();
    let left = dir.path().join(format!("uploads/7/u/.part-{id}"));
    std::fs::write(&left, [b'x'; 90]).unwrap();

    let full = uploads.put_chunk(UPLOAD, "1", whole(30), UNDECLARED).await;
    assert!(matches!(full, Err(Error::QuotaExceeded)));
    assert_eq!(uploads.sweep().await.unwrap(), 0);

    assert!(!left.exists());
    uploads
        .put_chunk(UPLOAD, "1", whole(30), UNDECLARED)
        .await
        .unwrap();
}

#[sqlx::test]
async fn whole_files_sent_at_once_over_two_servers_stay_within_the_room(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let servers = [
        server(&pool, dir.path()).await,
        server(&pool, dir.path()).await,
    ];
    servers[0].begin(UPLOAD).await.unwrap();
    let piece = servers[0].put_chunk(UPLOAD, "1", whole(40), UNDECLARED);
    piece.await.unwrap();

    let endless = || whole(35).chain(stream::pending());
    let first = servers[0].clone();
    let sending =
        tokio::spawn(async move { first.put_whole(PERSON, endless(), UNDECLARED, ()).await });
    until_reserved(&pool, |bytes| bytes >= 35).await;

    let beside = servers[1]
        .put_whole(PERSON, whole(35), UNDECLARED, ())
        .await;
    assert!(matches!(beside, Err(Error::QuotaExceeded)), "{beside:?}");
    let other = servers[1].put_whole(PERSON + 1, whole(35), UNDECLARED, ());
    assert_eq!(other.await.unwrap().0.size, 35);

    sending.abort();
    until_reserved(&pool, |bytes| bytes == 0).await;
    let cut = whole(35).chain(stream::iter([Err(io::Error::other("cut"))]));
    let cut = servers[0].put_whole(PERSON, cut, UNDECLARED, ()).await;
    assert!(matches!(cut, Err(Error::Io(_))), "{cut:?}");
    assert_eq!(reserved(&pool).await, 0);
    let after = servers[1]
        .put_whole(PERSON, whole(35), UNDECLARED, ())
        .await;
    assert_eq!(after.unwrap().0.size, 35);
    assert_eq!(files_in(&dir.path().join("staging")), 0);
}

#[sqlx::test]
async fn the_sweep_forgets_a_whole_file_of_a_stopped_server(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let uploads = server(&pool, dir.path()).await;
    sqlx::query("INSERT INTO upload_reservations (user_id, bytes, renewed_at) VALUES ($1, 90, 0)")
        .bind(PERSON)
        .execute(&pool)
        .await
        .unwrap();

    uploads.sweep().await.unwrap();

    assert_eq!(reserved(&pool).await, 0);
}
