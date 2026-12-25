use crate::files::upload;
use crate::support;
use acloud_core::backup::AppKey;
use acloud_core::testing::aging;
use acloud_core::{Cloud, CloudConfig as CoreConfig};
use acloud_files::testing::FolderStore;
use laravel::testing::prelude::*;

const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-remote-blob-tests",
    from_environment: true,
};

fn app_with_remote_blobs() -> Application {
    app::testing::configure()
        .with_services(|services| {
            services.singleton(async |app| {
                remote_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

async fn remote_cloud(config: &app::config::CloudConfig) -> laravel::Result<Cloud> {
    let url = support::empty_database(&config.database_url).await?;
    let remote = FolderStore::open(&config.data_dir.join("bucket"))?;
    app::services::open_with(
        CoreConfig {
            database_url: url,
            data: config.data_dir.clone(),
            max_connections: config.db_max_connections,
        },
        Some(remote),
        None,
    )
    .await
}

fn picture() -> Vec<u8> {
    let mut png = Vec::new();
    let picture = image::RgbImage::from_pixel(600, 300, image::Rgb([200, 30, 30]));
    image::DynamicImage::ImageRgb8(picture)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("encode");
    png
}

#[laravel::test(app = app_with_remote_blobs)]
async fn a_picture_that_lies_only_in_remote_storage_has_a_thumbnail(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let created = upload(&app, &account, "photo.png", picture(), "").await;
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

    let found = cloud
        .files
        .search(account.user.id, "zebrafinch", 10)
        .await
        .expect("search");

    let names: Vec<_> = found.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["notes.txt"]);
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
async fn the_sweep_removes_an_unused_blob_from_remote_storage(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let bytes = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from_static(
        b"nobody keeps this",
    ))]);
    let (blob, ()) = cloud
        .files
        .blobs()
        .store(bytes, None, ())
        .await
        .expect("a blob");
    aging::age_dead_blobs(&cloud.db).await.expect("long unused");

    cloud.blobs.sweep().await.expect("swept");

    let data = &app.config().section::<app::config::CloudConfig>().data_dir;
    assert!(!data.join("bucket").join(&blob.hash).exists());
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
