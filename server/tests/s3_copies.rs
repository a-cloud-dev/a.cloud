use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use acloud_core::{Cloud, CloudConfig};
use acloud_files::blobs::{Blobs, Name, Remote, RemoteBlobs};
use acloud_s3::testing::{Bucket, Flaw, config};
use acloud_s3::{S3BlobStore, S3Limits};
use anyhow::Context;

use crate::client::Request;
use crate::running::Running;
use crate::s3_memory::started_with;

pub const SIZE: usize = 40_000;
pub const LIMIT: u64 = 100_000;
pub const PART: u64 = 50_000;
const COPY_PART: u64 = 60_000;

pub struct Shelf {
    pub bucket: Bucket,
    pub store: Arc<S3BlobStore>,
    pub data: tempfile::TempDir,
    pub database: String,
}

impl Shelf {
    pub async fn new(flaw: Flaw) -> anyhow::Result<Self> {
        let bucket = Bucket::new(1, flaw);
        let limits = S3Limits {
            copy_part_bytes: COPY_PART,
            ..S3Limits::default()
        };
        let store = S3BlobStore::new(config(bucket.serve().await?), limits)?;
        Ok(Self {
            bucket,
            store: Arc::new(store),
            data: tempfile::tempdir()?,
            database: database().await?,
        })
    }

    pub async fn server(&self) -> anyhow::Result<Blobs> {
        opened(&self.database, self.data.path(), self.store.clone()).await
    }

    pub async fn put(&self, letter: char, size: usize) -> anyhow::Result<String> {
        let content = letter.to_string().repeat(size);
        let hash = blake3::hash(content.as_bytes()).to_string();
        let file = tempfile::NamedTempFile::new()?;
        std::fs::write(file.path(), content)?;
        self.store.put(Name::Blob(&hash), file.path()).await?;
        Ok(hash)
    }

    pub fn reads(&self, hash: &str) -> u32 {
        self.bucket
            .reads(&config(String::new()).object_key(Name::Blob(hash)))
    }

    pub fn files(&self) -> anyhow::Result<Vec<(String, u64)>> {
        files_in(self.data.path())
    }

    fn holds(&self, hash: &str) -> anyhow::Result<bool> {
        Ok(self.files()?.iter().any(|(name, _)| name == hash))
    }
}

async fn database() -> anyhow::Result<String> {
    let base = std::env::var("DATABASE_URL")?;
    Ok(acloud_core::testing::empty_database(&base).await?)
}

async fn opened(database: &str, data: &Path, store: Arc<S3BlobStore>) -> anyhow::Result<Blobs> {
    let config = CloudConfig {
        database_url: database.to_owned(),
        data: data.to_owned(),
        max_connections: 2,
        app_key: "a key only of the tests".to_owned(),
    };
    let remote = Remote {
        store,
        copy_bytes: LIMIT,
        part_bytes: PART,
        parts_at_once: Some(1),
    };
    Ok(Cloud::open_with(&config, Some(remote), None).await?.blobs)
}

pub fn files_in(root: &Path) -> anyhow::Result<Vec<(String, u64)>> {
    let mut folders: Vec<PathBuf> = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.metadata() {
                Ok(data) if data.is_dir() => folders.push(entry.path()),
                Ok(data) if data.len() >= 1_000 => files.push((name, data.len())),
                _ => {}
            }
        }
    }
    Ok(files)
}

pub async fn soon(is_so: impl Fn() -> anyhow::Result<bool>) -> anyhow::Result<bool> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if is_so()? {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Ok(false)
}

pub fn total(files: &[(String, u64)]) -> u64 {
    files.iter().map(|(_, size)| size).sum()
}

#[tokio::test]
async fn the_copy_used_longest_ago_makes_room_first() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let blobs = shelf.server().await?;
    let (first, second) = (shelf.put('a', SIZE).await?, shelf.put('b', SIZE).await?);
    let third = shelf.put('c', SIZE).await?;
    drop(blobs.local(&first).await?);
    drop(blobs.local(&second).await?);
    drop(blobs.local(&first).await?);

    drop(blobs.local(&third).await?);

    assert!(shelf.holds(&first)? && shelf.holds(&third)?);
    assert!(!shelf.holds(&second)?);
    Ok(())
}

#[tokio::test]
async fn a_copy_in_use_stays_and_makes_room_once_it_is_released() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let (blobs, other) = (shelf.server().await?, shelf.server().await?);
    let mut held = Vec::new();
    for letter in ['a', 'b', 'c'] {
        held.push(blobs.local(&shelf.put(letter, SIZE).await?).await?);
    }

    let last = shelf.put('d', SIZE).await?;
    drop(other.local(&last).await?);

    assert!(held.iter().all(|copy| copy.exists()));
    assert!(soon(|| Ok(!shelf.holds(&last)?)).await?);
    drop(held);
    assert!(soon(|| Ok(total(&shelf.files()?) <= LIMIT)).await?);
    Ok(())
}

#[tokio::test]
async fn a_file_larger_than_the_limit_goes_right_after_use_and_pushes_nothing_out()
-> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let blobs = shelf.server().await?;
    let small = shelf.put('a', SIZE).await?;
    let large = shelf.put('b', 200_000).await?;
    drop(blobs.local(&small).await?);

    let copy = blobs.local(&large).await?;

    assert_eq!(std::fs::metadata(&copy)?.len(), 200_000);
    drop(copy);
    assert!(soon(|| Ok(!shelf.holds(&large)?)).await?);
    assert!(shelf.holds(&small)?);
    Ok(())
}

#[tokio::test]
async fn two_readers_of_one_file_fetch_it_once() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::SlowReads).await?;
    let (blobs, other) = (shelf.server().await?, shelf.server().await?);
    let hash = shelf.put('a', SIZE).await?;

    let (one, same, elsewhere) =
        tokio::join!(blobs.local(&hash), blobs.local(&hash), other.local(&hash));

    for copy in [one?, same?, elsewhere?] {
        assert_eq!(std::fs::metadata(&copy)?.len(), SIZE as u64);
    }
    assert_eq!(shelf.reads(&hash), 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn many_readers_of_a_full_folder_always_find_their_file() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let servers = [shelf.server().await?, shelf.server().await?];
    let mut sizes = Vec::new();
    for (letter, size) in ('a'..='f').zip([10_000, 20_000, 30_000, 40_000, 50_000, 120_000]) {
        sizes.push((shelf.put(letter, size).await?, size as u64));
    }
    let mut readers = tokio::task::JoinSet::new();
    for reader in 0..12 {
        let (blobs, sizes) = (servers[reader % 2].clone(), sizes.clone());
        readers.spawn(async move {
            for step in 0..40 {
                let (hash, size) = &sizes[(reader * 7 + step * (reader + 1)) % sizes.len()];
                let copy = blobs.local(hash).await?;
                tokio::task::yield_now().await;
                anyhow::ensure!(std::fs::metadata(&copy)?.len() == *size);
            }
            Ok(())
        });
    }

    while let Some(done) = readers.join_next().await {
        done??;
    }

    assert!(soon(|| Ok(total(&shelf.files()?) <= LIMIT)).await?);
    Ok(())
}

#[tokio::test]
async fn a_reader_that_leaves_while_fetching_leaves_nothing_behind() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::SlowReads).await?;
    let blobs = shelf.server().await?;
    let hash = shelf.put('a', SIZE).await?;
    let brief = Duration::from_millis(100);

    let left = tokio::time::timeout(brief, blobs.local(&hash)).await;

    assert!(left.is_err());
    assert!(shelf.files()?.is_empty());
    assert_eq!(
        std::fs::metadata(&blobs.local(&hash).await?)?.len(),
        SIZE as u64
    );
    Ok(())
}

#[tokio::test]
async fn a_file_that_lies_only_on_this_disk_never_makes_room() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let blobs = shelf.server().await?;
    let hash = "e".repeat(64);
    let own = shelf.data.path().join("blobs/ee/ee").join(&hash);
    std::fs::create_dir_all(own.parent().context("a folder")?)?;
    std::fs::write(&own, vec![b'x'; SIZE])?;

    drop(blobs.local(&hash).await?);
    for letter in ['a', 'b', 'c', 'd'] {
        drop(blobs.local(&shelf.put(letter, SIZE).await?).await?);
    }

    assert!(own.exists());
    Ok(())
}

async fn upload(server: &Running, login: &str, name: &str) -> anyhow::Result<(String, i64)> {
    let shade = image::Rgb([name.as_bytes()[0]; 3]);
    let mut picture = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 8, shade).write_to(&mut picture, image::ImageFormat::Png)?;
    let mut body = picture.into_inner();
    body.resize(SIZE, 0);
    let hash = blake3::hash(&body).to_string();
    Ok((hash, put(server, login, name, body).await?))
}

pub async fn put(server: &Running, login: &str, name: &str, body: Vec<u8>) -> anyhow::Result<i64> {
    let path = format!("/remote.php/dav/files/root/{name}");
    let mut request = Request::new("PUT", &path);
    request.body = body;
    let reply = server
        .exchange(request.header("authorization", login))
        .await?;
    assert_eq!(reply.status, 201);
    let head = reply.head.to_ascii_lowercase();
    let (_, id) = head.split_once("oc-fileid: ").context("no id")?;
    let digits: String = id.chars().take_while(char::is_ascii_digit).collect();
    Ok(digits.parse()?)
}

#[tokio::test]
async fn the_start_of_a_file_is_read_without_a_copy() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let blobs = shelf.server().await?;
    let (full, empty) = (shelf.put('a', SIZE).await?, shelf.put('b', 0).await?);

    let start = blobs.start(&full, 2_000).await?;

    assert_eq!(start, vec![b'a'; 2_000]);
    assert!(blobs.start(&empty, 2_000).await?.is_empty());
    assert!(!shelf.holds(&full)?);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thumbnail_that_exists_needs_no_original() -> anyhow::Result<()> {
    let bucket = Bucket::new(1, Flaw::Nothing);
    let (server, login) = started_with(&bucket, &[("S3_COPY_BYTES", "0".to_owned())]).await?;
    let mut picture = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(600, 300).write_to(&mut picture, image::ImageFormat::Png)?;
    let picture = picture.into_inner();
    let mut settings = config(String::new());
    settings.prefix = String::new();
    let key = settings.object_key(Name::Blob(blake3::hash(&picture).to_hex().as_str()));
    let id = put(&server, &login, "photo.png", picture).await?;

    for _ in 0..2 {
        let request = Request::get(&format!("/files/{id}/thumbnail?size=256"));
        assert_eq!(server.exchange(request).await?.status, 200);
    }

    assert_eq!(bucket.reads(&key), 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn two_processes_share_one_folder_of_copies() -> anyhow::Result<()> {
    let bucket = Bucket::new(1, Flaw::SlowReads);
    let (one, login) = started_with(&bucket, &[("S3_COPY_BYTES", LIMIT.to_string())]).await?;
    let mut files = Vec::new();
    for name in ["a.png", "b.png", "c.png", "d.png"] {
        files.push(upload(&one, &login, name).await?);
    }
    let two = one.beside().await;
    let value = |name: &str| {
        let found = one.environment.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| value.clone()).context("not set")
    };
    let (data, endpoint) = (PathBuf::from(value("DATA_DIR")?), value("S3_ENDPOINT")?);
    let mut settings = config(endpoint);
    settings.prefix = String::new();
    let key = settings.object_key(Name::Blob(&files[0].0));
    let store = Arc::new(S3BlobStore::new(settings, S3Limits::default())?);
    let here = opened(&database().await?, &data, store).await?;
    let picture = |id: i64| Request::get(&format!("/files/{id}/thumbnail?size=256"));

    let (left, right) = tokio::join!(
        one.exchange(picture(files[0].1)),
        two.exchange(picture(files[0].1))
    );
    assert_eq!((left?.status, right?.status), (200, 200));
    assert_eq!(bucket.reads(&key), 1);

    let held = here.local(&files[0].0).await?;
    for (index, (_, id)) in files.iter().enumerate().skip(1) {
        let server = if index % 2 == 0 { &one } else { &two };
        assert_eq!(server.exchange(picture(*id)).await?.status, 200);
    }

    assert!(held.exists());
    assert_eq!(bucket.reads(&key), 1);
    assert!(soon(|| Ok(total(&files_in(&data)?) <= LIMIT)).await?);
    Ok(())
}
