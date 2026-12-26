use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use acloud_base::Error;
use acloud_files::blobs::{Name, RemoteBlobs};
use acloud_render::{Thumbnails, Visitor, Wanted};
use acloud_s3::testing::{Bucket, Flaw};

use crate::client::Request;
use crate::s3_copies::{LIMIT, SIZE, Shelf, files_in, soon, total};
use crate::s3_memory::started_with;

fn parts(copies: &Path) -> std::io::Result<usize> {
    let names = std::fs::read_dir(copies)?.map(|entry| entry.map(|entry| entry.path()));
    let paths: Vec<PathBuf> = names.collect::<std::io::Result<_>>()?;
    let is_part = |path: &&PathBuf| path.extension().is_some_and(|name| name == "part");
    Ok(paths.iter().filter(is_part).count())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_few_files_are_fetched_at_a_time() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::TricklingReads).await?;
    let blobs = shelf.server().await?;
    let mut readers = tokio::task::JoinSet::new();
    for letter in 'a'..='t' {
        let (blobs, hash) = (blobs.clone(), shelf.put(letter, SIZE).await?);
        readers.spawn(async move { blobs.local(&hash).await.map(drop) });
    }

    let mut most = 0;
    while !readers.is_empty() {
        most = most.max(parts(&shelf.data.path().join("copies"))?);
        while let Some(done) = readers.try_join_next() {
            done??;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }

    assert!((1..=4).contains(&most), "{most} at a time");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_on_its_way_already_counts() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::HangingReads).await?;
    let blobs = shelf.server().await?;
    let copies = shelf.data.path().join("copies");
    for (name, content) in [("one", "1"), ("two", "2")] {
        std::fs::write(copies.join(name), content.repeat(SIZE))?;
    }
    blobs.sweep().await?;
    let hash = shelf.put('a', SIZE).await?;

    let reader = tokio::spawn(async move { blobs.local(&hash).await.map(drop) });

    let is_counted = || {
        let files = files_in(&copies)?;
        let is_on_its_way = files.iter().any(|(name, _)| name.ends_with(".part"));
        Ok(is_on_its_way && files.len() == 2 && total(&files) <= LIMIT)
    };
    assert!(soon(is_counted).await?);
    reader.abort();
    Ok(())
}

#[tokio::test]
async fn content_that_is_not_what_was_asked_for_is_never_kept() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let wrong = "a".repeat(64);
    let file = tempfile::NamedTempFile::new()?;
    std::fs::write(file.path(), vec![b'x'; SIZE])?;
    shelf.store.put(Name::Blob(&wrong), file.path()).await?;
    let elsewhere = Shelf::new(Flaw::ReadsRedirect).await?;
    let hash = elsewhere.put('b', SIZE).await?;

    for (shelf, hash) in [(&shelf, wrong), (&elsewhere, hash)] {
        let copy = shelf.server().await?.local(&hash).await;

        assert!(matches!(copy, Err(Error::Storage { is_write: false })));
        assert!(!shelf.data.path().join("copies").join(&hash).exists());
        assert!(shelf.files()?.is_empty());
    }
    Ok(())
}

#[tokio::test]
async fn whoever_waits_for_a_file_fails_with_the_first_failure() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::SlowReads).await?;
    let blobs = shelf.server().await?;
    let missing = "a".repeat(64);

    let readers = (0..5).map(|_| blobs.local(&missing));
    let copies = futures_util::future::join_all(readers).await;

    assert!(
        copies
            .iter()
            .all(|copy| matches!(copy, Err(Error::NotFound)))
    );
    assert_eq!(shelf.reads(&missing), 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_store_did_not_take_is_not_in_the_folder() -> anyhow::Result<()> {
    let bucket = Bucket::new(1, Flaw::PutsRedirect);
    let (server, login) = started_with(&bucket, &[]).await?;
    let path = "/remote.php/dav/files/root/lost.txt";
    let mut put = Request::new("PUT", path);
    put.body = b"lost".to_vec();

    let answer = server.exchange(put.header("authorization", &login)).await?;

    assert!(answer.status >= 500);
    let get = Request::get(path).header("authorization", &login);
    assert_eq!(server.exchange(get).await?.status, 404);
    Ok(())
}

const fn picture(visitor: Visitor, content: &str) -> Wanted<'_> {
    Wanted {
        visitor,
        content,
        mime: "image/png",
        size: 256,
        is_remote: true,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_visitor_does_not_keep_the_others_waiting() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::SlowReads).await?;
    let blobs = shelf.server().await?;
    let thumbnails = Arc::new(Thumbnails::new(shelf.data.path().join("thumbnails")));
    let mut crowd = tokio::task::JoinSet::new();
    let mut wanted = Vec::new();
    for letter in 'a'..='t' {
        let hash = shelf.put(letter, SIZE).await?;
        wanted.push(hash.clone());
        let (thumbnails, blobs) = (thumbnails.clone(), blobs.clone());
        crowd.spawn(async move {
            let wanted = picture(Visitor::Person(1), &hash);
            let _no_picture = thumbnails.get(wanted, blobs.local(&hash)).await;
        });
    }
    let copies = shelf.data.path().join("copies");
    assert!(soon(|| Ok(parts(&copies)? > 0)).await?);
    let hash = shelf.put('u', SIZE).await?;

    let other = picture(Visitor::Address("192.0.2.1".to_owned()), &hash);
    let _no_picture = thumbnails.get(other, blobs.local(&hash)).await;

    assert_eq!(shelf.reads(&hash), 1);
    let begun: u32 = wanted.iter().map(|hash| shelf.reads(hash)).sum();
    assert!(begun <= 6, "{begun} of the crowd came first");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_goes_on_when_the_first_reader_leaves() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::SlowReads).await?;
    let blobs = shelf.server().await?;
    let hash = shelf.put('a', SIZE).await?;
    let (first, name) = (blobs.clone(), hash.clone());
    let leaving = tokio::spawn(async move { first.local(&name).await.map(drop) });
    assert!(soon(|| Ok(shelf.reads(&hash) == 1)).await?);

    let (copy, ()) = tokio::join!(blobs.local(&hash), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        leaving.abort();
    });

    assert_eq!(std::fs::metadata(&copy?)?.len(), SIZE as u64);
    assert_eq!(shelf.reads(&hash), 1);
    Ok(())
}
