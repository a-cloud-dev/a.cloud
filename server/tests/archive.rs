#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

async fn put(cloud: &Cloud, user: i64, parent: i64, name: &str, text: &'static str) -> i64 {
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(text))]);
    let blob = cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .expect("blob")
        .0;
    cloud
        .files
        .put(user, acloud_core::files::Put::new(parent, name, blob))
        .await
        .expect("file")
        .entry
        .node
        .id
}

#[laravel::test(app = support::app)]
async fn files_and_folders_download_as_one_zip(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(alice.user.id).await.expect("root");
    let folder = cloud
        .files
        .create_dir(alice.user.id, root.node.id, "Docs")
        .await
        .expect("folder");
    let inner = put(&cloud, alice.user.id, folder.node.id, "inner.txt", "inside").await;
    let top = put(&cloud, alice.user.id, root.node.id, "top.txt", "outside").await;

    let response = app
        .get(format!("/files/archive?ids={},{top}", folder.node.id))
        .acting_as(&alice)
        .await;
    response.assert_ok();
    let body = response.text();
    assert!(body.starts_with("PK"));
    for expected in ["Docs/inner.txt", "top.txt", "inside", "outside"] {
        assert!(body.contains(expected), "{expected} is missing");
    }
    assert_ne!(inner, top);
}

#[laravel::test(app = support::app)]
async fn nobody_downloads_another_persons_files_as_a_zip(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(alice.user.id).await.expect("root");
    let secret = put(&cloud, alice.user.id, root.node.id, "secret.txt", "private").await;

    app.get(format!("/files/archive?ids={secret}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get("/files/archive?ids=abc")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
}
