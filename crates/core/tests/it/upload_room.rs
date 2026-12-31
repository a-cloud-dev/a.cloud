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
    let blobs = Blobs::open(db.clone(), folder, None).unwrap();
    Uploads::new(db, blobs)
}

async fn stored(uploads: &Uploads, upload: Upload<'_>) -> i64 {
    let chunks = uploads.chunks(upload).await.unwrap();
    chunks.iter().map(|chunk| chunk.size).sum()
}

async fn reserved(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(sum(bytes), 0)::bigint FROM upload_reservations")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn until_reserved(pool: &PgPool, is_reached: impl Fn(i64) -> bool) {
    for _ in 0..800 {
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

async fn taken_away(uploads: &Uploads, open: &[Upload<'_>]) -> i64 {
    let mut bytes = 0;
    for upload in open {
        bytes += stored(uploads, *upload).await;
        uploads.abort(*upload).await.unwrap();
    }
    bytes
}

fn accepted_of(answers: Vec<acloud_base::Result<()>>) -> usize {
    let (accepted, refused): (Vec<_>, Vec<_>) = answers.into_iter().partition(Result::is_ok);
    for error in refused.into_iter().filter_map(Result::err) {
        assert!(matches!(error, Error::QuotaExceeded), "{error:?}");
    }
    accepted.len()
}

async fn all_at_once(pool: &PgPool, names: &[&'static str], declared: Option<i64>) -> (usize, i64) {
    let dir = tempfile::tempdir().unwrap();
    let servers = [
        server(pool, dir.path()).await,
        server(pool, dir.path()).await,
    ];
    let open: Vec<_> = names
        .iter()
        .map(|name| Upload {
            person: PERSON,
            name,
        })
        .collect();
    for upload in &open {
        servers[0].begin(*upload).await.unwrap();
    }
    let mut pieces = JoinSet::new();
    for number in 0..PIECES {
        let uploads = servers[number % servers.len()].clone();
        let upload = open[number / servers.len() % open.len()];
        let space = Space {
            limit: Some(LIMIT),
            declared,
        };
        pieces.spawn(async move {
            uploads
                .put_chunk(upload, &number.to_string(), slow(), space)
                .await
        });
    }
    let accepted = accepted_of(pieces.join_all().await);
    assert_eq!(files_in(&dir.path().join("pieces")), accepted);
    assert_eq!(reserved(pool).await, 0);
    let bytes = taken_away(&servers[1], &open).await;
    assert_eq!(files_in(&dir.path().join("pieces")), 0);
    (accepted, bytes)
}

#[sqlx::test]
async fn pieces_sent_at_once_over_two_servers_stay_within_the_room(pool: PgPool) {
    let (accepted, bytes) = all_at_once(&pool, &["u"], Some(WHOLE)).await;
    assert_eq!((accepted, bytes), (3, 3 * WHOLE));

    let (accepted, bytes) = all_at_once(&pool, &["u"], Some(LIMIT / 2)).await;
    assert_eq!((accepted, bytes), (2, 2 * WHOLE));

    let (_, bytes) = all_at_once(&pool, &["u"], None).await;
    assert!(bytes <= LIMIT, "{bytes}");
}

#[sqlx::test]
async fn two_uploads_at_once_share_the_room_of_one_person(pool: PgPool) {
    let both = ["u", "v"];
    let (accepted, bytes) = all_at_once(&pool, &both, Some(WHOLE)).await;
    assert_eq!((accepted, bytes), (3, 3 * WHOLE));

    let (_, bytes) = all_at_once(&pool, &both, None).await;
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
    assert_eq!(files_in(&dir.path().join("pieces")), 1);
}

#[sqlx::test]
async fn the_sweep_gives_back_what_a_stopped_server_left(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let uploads = server(&pool, dir.path()).await;
    uploads.begin(UPLOAD).await.unwrap();
    sqlx::query(
        "INSERT INTO upload_reservations (user_id, upload, bytes, renewed_at)
         VALUES ($1, 'u', 90, 0)",
    )
    .bind(PERSON)
    .execute(&pool)
    .await
    .unwrap();

    let full = uploads.put_chunk(UPLOAD, "1", whole(30), UNDECLARED).await;
    assert!(matches!(full, Err(Error::QuotaExceeded)));
    assert_eq!(uploads.sweep().await.unwrap(), 0);

    assert_eq!(reserved(&pool).await, 0);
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
    assert!(cut.is_err(), "{cut:?}");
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

#[sqlx::test]
async fn an_upload_with_a_limit_of_its_own_keeps_no_more(pool: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let uploads = server(&pool, dir.path()).await;
    uploads.begin_capped(UPLOAD, Some(100)).await.unwrap();
    let wide = Space {
        limit: None,
        declared: None,
    };

    uploads
        .put_chunk(UPLOAD, "1", whole(60), wide)
        .await
        .unwrap();
    let past = uploads.put_chunk(UPLOAD, "2", whole(60), wide).await;

    assert!(matches!(past, Err(Error::QuotaExceeded)));
    assert_eq!(files_in(&dir.path().join("pieces")), 1);
}
