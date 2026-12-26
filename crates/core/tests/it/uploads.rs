use acloud_base::Error;
use acloud_core::testing::aging;
use acloud_files::uploads::{Space, Upload};
use bytes::Bytes;
use sqlx::PgPool;

use crate::common::*;

fn body(
    text: &'static str,
) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> + Send {
    futures_util::stream::iter([Ok(Bytes::from(text))])
}

fn upload(person: i64, name: &str) -> Upload<'_> {
    Upload { person, name }
}

fn within(limit: i64) -> Space {
    Space {
        limit: Some(limit),
        declared: None,
    }
}

#[sqlx::test]
async fn chunks_assemble_in_numeric_order_and_the_folder_disappears_when_finished(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    up.begin(upload(1, "u-1")).await.unwrap();
    assert!(matches!(
        up.begin(upload(1, "u-1")).await,
        Err(Error::AlreadyExists(_))
    ));
    for (name, text) in [("10", "c"), ("2", "b"), ("1", "a")] {
        up.put_chunk(upload(1, "u-1"), name, body(text), Space::default())
            .await
            .unwrap();
    }
    let names: Vec<_> = up
        .chunks(upload(1, "u-1"))
        .await
        .unwrap()
        .into_iter()
        .map(|chunk| chunk.name)
        .collect();
    assert_eq!(names, ["1", "2", "10"]);
    assert!(matches!(
        up.assemble(upload(1, "u-1"), Some(9), None).await,
        Err(Error::Invalid { .. })
    ));
    let blob = up.assemble(upload(1, "u-1"), Some(3), None).await.unwrap();
    assert_eq!(blob.size, 3);
    assert_eq!(
        std::fs::read(w.cloud.blobs.local(&blob.hash).await.unwrap()).unwrap(),
        b"abc"
    );
    up.abort(upload(1, "u-1")).await.unwrap();
    assert!(matches!(
        up.chunks(upload(1, "u-1")).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn lexical_order_applies_when_names_are_not_all_numeric(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    up.begin(upload(1, "u")).await.unwrap();
    for name in ["b", "10", "a"] {
        up.put_chunk(upload(1, "u"), name, body("x"), Space::default())
            .await
            .unwrap();
    }
    let names: Vec<_> = up
        .chunks(upload(1, "u"))
        .await
        .unwrap()
        .into_iter()
        .map(|chunk| chunk.name)
        .collect();
    assert_eq!(names, ["10", "a", "b"]);
    up.abort(upload(1, "u")).await.unwrap();
    assert!(matches!(
        up.abort(upload(1, "u")).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn traversal_and_odd_names_are_rejected_before_touching_disk(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    let long = "a".repeat(129);
    for bad in ["", "..", "../x", "a/b", "a.b", "a b", long.as_str(), "ü"] {
        assert!(
            matches!(up.begin(upload(1, bad)).await, Err(Error::Invalid { .. })),
            "{bad:?}"
        );
        assert!(matches!(
            up.chunks(upload(1, bad)).await,
            Err(Error::Invalid { .. })
        ));
        assert!(matches!(
            up.assemble(upload(1, bad), None, None).await,
            Err(Error::Invalid { .. })
        ));
        assert!(matches!(
            up.abort(upload(1, bad)).await,
            Err(Error::Invalid { .. })
        ));
        assert!(matches!(
            up.put_chunk(upload(1, "ok"), bad, body("x"), Space::default())
                .await,
            Err(Error::Invalid { .. })
        ));
    }
    up.begin(upload(1, "ok")).await.unwrap();
    assert!(matches!(
        up.put_chunk(upload(1, "ok"), "../../escape", body("x"), Space::default())
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(!w._dir.path().join("escape").exists());
}

#[sqlx::test]
async fn chunk_limits_cover_all_chunks_and_leave_no_partial_files(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    up.begin(upload(1, "u")).await.unwrap();
    up.put_chunk(upload(1, "u"), "1", body("abcd"), within(6))
        .await
        .unwrap();
    let over = up
        .put_chunk(upload(1, "u"), "2", body("abc"), within(6))
        .await;
    assert!(matches!(over, Err(Error::QuotaExceeded)));
    up.put_chunk(upload(1, "u"), "1", body("abcdef"), within(6))
        .await
        .unwrap();
    let listing: Vec<_> = std::fs::read_dir(w._dir.path().join("pieces"))
        .unwrap()
        .collect();
    assert_eq!(listing.len(), 1);
    assert!(matches!(
        up.assemble(upload(1, "u"), None, Some(3)).await,
        Err(Error::QuotaExceeded)
    ));
}

#[sqlx::test]
async fn stale_uploads_are_swept_after_a_day(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    up.begin(upload(7, "old")).await.unwrap();
    up.begin(upload(7, "fresh")).await.unwrap();
    assert_eq!(up.sweep().await.unwrap(), 0);
    aging::age_upload(&w.db, 7, "old").await.unwrap();
    assert_eq!(up.sweep().await.unwrap(), 1);
    assert!(up.chunks(upload(7, "fresh")).await.is_ok());
    assert!(matches!(
        up.chunks(upload(7, "old")).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn assemble_keeps_the_chunks_until_the_caller_finishes(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    up.begin(upload(1, "u")).await.unwrap();
    up.put_chunk(upload(1, "u"), "1", body("abc"), Space::default())
        .await
        .unwrap();
    let first = up.assemble(upload(1, "u"), Some(3), None).await.unwrap();
    let second = up.assemble(upload(1, "u"), Some(3), None).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(up.chunks(upload(1, "u")).await.unwrap().len(), 1);
    up.abort(upload(1, "u")).await.unwrap();
    assert!(matches!(
        up.abort(upload(1, "u")).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        up.chunks(upload(1, "u")).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn delete_chunk_removes_one_chunk_validates_names_and_reports_missing(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    up.begin(upload(1, "u")).await.unwrap();
    up.put_chunk(upload(1, "u"), "1", body("a"), Space::default())
        .await
        .unwrap();
    up.put_chunk(upload(1, "u"), "2", body("b"), Space::default())
        .await
        .unwrap();
    up.delete_chunk(upload(1, "u"), "1").await.unwrap();
    assert!(matches!(
        up.delete_chunk(upload(1, "u"), "1").await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        up.delete_chunk(upload(1, "nope"), "1").await,
        Err(Error::NotFound)
    ));
    for bad in ["", "..", "../u", "a/b"] {
        assert!(matches!(
            up.delete_chunk(upload(1, "u"), bad).await,
            Err(Error::Invalid { .. })
        ));
    }
    assert_eq!(up.chunks(upload(1, "u")).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn other_bytes_in_the_file_of_a_piece_are_no_file(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    let holiday = upload(1, "holiday");
    up.begin(holiday).await.unwrap();
    up.put_chunk(holiday, "1", body("mine"), Space::default())
        .await
        .unwrap();
    let pieces = std::fs::read_dir(w._dir.path().join("pieces")).unwrap();
    for piece in pieces {
        std::fs::write(piece.unwrap().path(), "miue").unwrap();
    }

    let assembled = up.assemble(holiday, Some(4), None).await;

    assert!(matches!(assembled, Err(Error::Storage { is_write: false })));
    assert_eq!(up.chunks(holiday).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn the_folder_of_older_uploads_is_emptied_and_stays(db: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let older = dir.path().join("uploads");
    std::fs::create_dir_all(older.join("7/holiday")).unwrap();
    std::fs::write(older.join("7/holiday/1"), "old").unwrap();
    std::fs::write(older.join("note"), "old").unwrap();

    acloud_core::Cloud::with_pool(db, dir.path()).unwrap();

    assert_eq!(std::fs::read_dir(&older).unwrap().count(), 0);
}

#[sqlx::test]
async fn an_upload_of_the_same_name_belongs_to_one_person_only(db: PgPool) {
    let w = world(db);
    let up = &w.cloud.uploads;
    let (mine, theirs) = (upload(1, "holiday"), upload(2, "holiday"));
    up.begin(mine).await.unwrap();
    up.put_chunk(mine, "1", body("mine"), Space::default())
        .await
        .unwrap();

    let taken = [
        up.chunks(theirs).await.err(),
        up.assemble(theirs, None, None).await.err(),
        up.delete_chunk(theirs, "1").await.err(),
        up.put_chunk(theirs, "1", body("theirs"), Space::default())
            .await
            .err(),
    ];
    assert!(
        taken
            .iter()
            .all(|error| matches!(error, Some(Error::NotFound))),
        "{taken:?}"
    );
    up.begin(theirs).await.unwrap();
    up.abort(theirs).await.unwrap();

    assert_eq!(up.assemble(mine, None, None).await.unwrap().size, 4);
}
