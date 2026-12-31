#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::testing::aging::age_page_files;
use laravel::testing::prelude::*;

const DAY: i64 = 86_400;

async fn shared_by_another_server(app: &Application, files: &[(&str, &[u8])]) {
    let folder = tempfile::tempdir().expect("a folder");
    for (name, bytes) in files {
        std::fs::write(folder.path().join(name), bytes).expect("a page file");
    }
    let cloud = app.resolve::<Cloud>().await;
    app::services::page_files::share(&cloud.page_files, folder.path())
        .await
        .expect("shared");
}

#[laravel::test(app = support::app)]
async fn a_server_answers_for_the_page_files_of_another_version(app: Application) {
    let script: (&str, &[u8]) = ("other-script-a1.js", b"plain");
    let packed: (&str, &[u8]) = ("other-script-a1.js.gz", b"packed");
    let font: (&str, &[u8]) = ("other-font-a1.woff2", b"font");
    shared_by_another_server(&app, &[script, packed, font]).await;

    let answered = app
        .get("/build/assets/other-script-a1.js")
        .header("accept-encoding", "gzip, br")
        .await;
    answered
        .assert_ok()
        .assert_header("content-encoding", "gzip")
        .assert_header("content-type", "text/javascript")
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    let font = app.get("/build/assets/other-font-a1.woff2").await;
    font.assert_ok().assert_header("content-type", "font/woff2");
    app.get("/build/assets/never-built.js")
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn page_files_nobody_has_any_more_are_forgotten_after_a_week(app: Application) {
    shared_by_another_server(&app, &[("left-font-b2.woff2", b"font")]).await;
    let cloud = app.resolve::<Cloud>().await;

    age_page_files(&cloud.db, 6 * DAY).await.unwrap();
    app.tick("sweep-storage").await.unwrap();
    app.get("/build/assets/left-font-b2.woff2")
        .await
        .assert_ok();
    age_page_files(&cloud.db, 2 * DAY).await.unwrap();
    app.tick("sweep-storage").await.unwrap();

    app.get("/build/assets/left-font-b2.woff2")
        .await
        .assert_not_found();
}
