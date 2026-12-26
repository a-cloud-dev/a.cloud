#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

async fn put(cloud: &Cloud, user: i64, parent: i64, text: &'static str) -> i64 {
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
        .put(user, acloud_core::files::Put::new(parent, "plan.txt", blob))
        .await
        .expect("file")
        .entry
        .node
        .id
}

#[laravel::test(app = support::app)]
async fn an_older_version_downloads_for_the_owner_and_nobody_else(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(alice.user.id).await.expect("root");
    let file = put(&cloud, alice.user.id, root.node.id, "first draft").await;
    put(&cloud, alice.user.id, root.node.id, "second draft").await;
    let versions = acloud_core::testing::history::versions(&cloud, alice.user.id, file)
        .await
        .expect("versions");
    let old = versions.first().expect("an older version").id;

    let mine = app
        .get(format!("/versions/{old}/content"))
        .acting_as(&alice)
        .await;
    mine.assert_ok();
    assert_eq!(mine.text(), "first draft");
    app.get(format!("/versions/{old}/content"))
        .acting_as(&bob)
        .await
        .assert_not_found();
}
