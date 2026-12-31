use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::files::upload;
use crate::support;
use acloud_base::Error;
use acloud_core::backup::AppKey;
use acloud_core::testing::aging;
use acloud_core::{Cloud, CloudConfig as CoreConfig};
use acloud_files::blobs::{
    Backend, BlobStream, BoxFuture, Name, PART_BYTES, Parts, Remote, RemoteBlobs,
};
use acloud_files::testing::FolderStore;
use app::support::archive;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::StreamExt;
use laravel::testing::prelude::*;
use serde_json::json;
use tower::ServiceExt;

const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-remote-blob-tests",
    from_environment: true,
};

fn app_with_remote_blobs() -> Application {
    app::testing::configure()
        .with_services(|services| {
            services.singleton(async |app| {
                let config = app.config().section::<app::config::CloudConfig>();
                let remote = FolderStore::open(&config.data_dir.join("bucket"))?;
                cloud_with(config, remote).await
            });
        })
        .create()
}

fn app_with_a_refusing_store() -> Application {
    app::testing::configure()
        .with_services(|services| {
            services.singleton(async |app| {
                let config = app.config().section::<app::config::CloudConfig>();
                cloud_with(config, Arc::new(RefusingStore)).await
            });
        })
        .create()
}

async fn cloud_with(
    config: &app::config::CloudConfig,
    remote: Arc<dyn RemoteBlobs>,
) -> laravel::Result<Cloud> {
    let url = support::empty_database(&config.database_url).await?;
    app::services::open_with(
        CoreConfig {
            database_url: url,
            data: config.data_dir.clone(),
            max_connections: config.db_max_connections,
            app_key: "a key only of the tests".to_owned(),
        },
        Some(Remote {
            store: remote,
            copy_bytes: u64::MAX,
            part_bytes: PART_BYTES,
            parts_at_once: None,
        }),
        None,
    )
    .await
}

fn picture() -> image::ImageResult<Vec<u8>> {
    let mut png = Vec::new();
    let picture = image::RgbImage::from_pixel(600, 300, image::Rgb([200, 30, 30]));
    image::DynamicImage::ImageRgb8(picture)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)?;
    Ok(png)
}

#[laravel::test(app = app_with_remote_blobs)]
async fn a_picture_that_lies_only_in_remote_storage_has_a_thumbnail(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let created = upload(
        &app,
        &account,
        "photo.png",
        picture().expect("a picture"),
        "",
    )
    .await;
    let id = created.json()["id"].as_i64().expect("id");

    app.get(format!("/files/{id}/thumbnail?size=256"))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp");
}

#[laravel::test(app = app_with_remote_blobs)]
async fn the_words_of_a_file_in_remote_storage_are_found(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let words = b"the zebrafinch sings".to_vec();
    upload(&app, &account, "notes.txt", words, "")
        .await
        .assert_created();
    let cloud = app.resolve::<Cloud>().await;
    cloud.search.index_now().await.expect("indexed");

    let found = app
        .get("/search/full?q=zebrafinch&longer=true")
        .acting_as(&account)
        .await;

    found.assert_ok();
    assert_eq!(
        found.json()["groups"][0]["hits"][0]["title"],
        json!("notes.txt")
    );
}

#[laravel::test(app = app_with_remote_blobs)]
async fn files_in_remote_storage_are_backed_up(app: Application) {
    let account = support::member(&app, "alice", false).await;
    upload(&app, &account, "notes.txt", b"kept".to_vec(), "")
        .await
        .assert_created();
    let cloud = app.resolve::<Cloud>().await;
    let target = tempfile::tempdir().expect("a directory");

    let manifest = cloud
        .backups
        .create(target.path(), KEY)
        .await
        .expect("a backup");

    assert_eq!(manifest.blob_count, 1);
}

#[laravel::test(app = app_with_remote_blobs)]
async fn the_sweep_removes_an_unused_blob_and_its_copy_from_remote_storage(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let bytes = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from_static(
        b"nobody keeps this",
    ))]);
    let (blob, ()) = cloud.blobs.store(bytes, None, ()).await.expect("a blob");
    drop(cloud.blobs.local(&blob.hash).await.expect("a copy"));
    aging::age_dead_blobs(&cloud.db).await.expect("long unused");

    cloud.blobs.sweep().await.expect("swept");

    let data = &app.config().section::<app::config::CloudConfig>().data_dir;
    assert!(!data.join("bucket").join(&blob.hash).exists());
    assert!(!data.join("copies").join(&blob.hash).exists());
}

#[laravel::test(app = app_with_remote_blobs)]
async fn files_in_remote_storage_download_as_a_zip(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let created = upload(&app, &account, "notes.txt", b"kept".to_vec(), "").await;
    let id = created.json()["id"].as_i64().expect("id");

    app.get(format!("/files/archive?ids={id}"))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_header("content-type", "application/zip");
}

#[derive(Debug)]
struct RefusingStore;

impl RemoteBlobs for RefusingStore {
    fn backend(&self) -> Backend {
        Backend::S3
    }

    fn put<'a>(&'a self, _: Name<'a>, _: &'a Path) -> BoxFuture<'a, acloud_base::Result<()>> {
        Box::pin(async { Err(Error::Storage { is_write: true }) })
    }

    fn begin<'a>(&'a self, _: Name<'a>) -> BoxFuture<'a, acloud_base::Result<Box<dyn Parts>>> {
        Box::pin(async { Err(Error::Storage { is_write: true }) })
    }

    fn copy<'a>(
        &'a self,
        _: Name<'a>,
        _: Name<'a>,
        _: u64,
    ) -> BoxFuture<'a, acloud_base::Result<()>> {
        Box::pin(async { Err(Error::Storage { is_write: true }) })
    }

    fn read<'a>(
        &'a self,
        _: Name<'a>,
        _: Range<u64>,
    ) -> BoxFuture<'a, acloud_base::Result<BlobStream>> {
        Box::pin(async { Err(Error::Storage { is_write: false }) })
    }

    fn fetch<'a>(&'a self, _: Name<'a>) -> BoxFuture<'a, acloud_base::Result<(u64, BlobStream)>> {
        Box::pin(async { Err(Error::Storage { is_write: false }) })
    }

    fn delete<'a>(&'a self, _: Name<'a>) -> BoxFuture<'a, acloud_base::Result<()>> {
        Box::pin(async { Err(Error::Storage { is_write: true }) })
    }

    fn abort_leftovers(&self, _: Duration) -> BoxFuture<'_, acloud_base::Result<u64>> {
        Box::pin(async { Err(Error::Storage { is_write: true }) })
    }
}

#[laravel::test(app = app_with_a_refusing_store)]
async fn a_store_that_refuses_is_a_server_error_in_the_browser_and_for_sync(app: Application) {
    let account = support::member(&app, "alice", false).await;

    let browser = upload(&app, &account, "notes.txt", b"lost".to_vec(), "").await;
    let cloud = app.resolve::<Cloud>().await;
    let put = Request::put("/remote.php/dav/files/alice/notes.txt")
        .header("authorization", support::basic("alice", support::PASSWORD))
        .body(Body::from("lost"));
    let sync = app::http::server::router(&app, &cloud)
        .oneshot(put.expect("a request"))
        .await
        .expect("an answer");

    browser.assert_status(502);
    assert_eq!(sync.status(), StatusCode::BAD_GATEWAY);
}

#[laravel::test(app = app_with_remote_blobs)]
async fn an_archive_that_nobody_reads_any_more_holds_no_copy(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let created = upload(&app, &account, "film.bin", vec![b'x'; 4_000_000], "").await;
    let id = created.json()["id"].as_i64().expect("id");
    let cloud = app.resolve::<Cloud>().await;
    let hash = blake3::hash(&vec![b'x'; 4_000_000]).to_string();
    let copy = cloud.blobs.local(&hash).await.expect("a copy");
    let file = std::fs::File::open(&copy).expect("the copy");
    drop(copy);
    let plan = archive::plan(&cloud, account.user.id, &[id]).await;
    let mut parts = Box::pin(archive::stream(
        &cloud,
        account.user.id,
        cloud.transfers.share(Some(account.user.id), ""),
        plan.expect("a plan"),
    ));
    parts.next().await.expect("a start").expect("bytes");
    assert!(file.try_lock().is_err());

    drop(parts);

    let started = std::time::Instant::now();
    while file.try_lock().is_err() {
        assert!(started.elapsed() < Duration::from_secs(30), "still held");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
