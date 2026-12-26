#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::filing::{Put, Target};
use acloud_files::Permissions;
use laravel::testing::prelude::*;

async fn store(cloud: &Cloud, text: &'static str) -> acloud_files::blobs::StoredBlob {
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(text))]);
    cloud.blobs.store(stream, None, ()).await.expect("blob").0
}

async fn kinds(app: &Application, who: &app::support::Account, file: i64) -> Vec<String> {
    let response = app
        .get(format!("/files/{file}/activity"))
        .acting_as(who)
        .header("accept", "application/json")
        .await;
    response.assert_ok();
    response
        .json()
        .as_array()
        .expect("events")
        .iter()
        .map(|event| event["kind"].as_str().expect("kind").to_owned())
        .collect()
}

async fn put_file(cloud: &Cloud, user: i64, parent: i64, text: &'static str) -> i64 {
    let blob = store(cloud, text).await;
    cloud
        .files()
        .put(user, Put::new(parent, "plan.txt", blob))
        .await
        .expect("put")
        .entry
        .node
        .id
}

async fn share_with(cloud: &Cloud, owner: i64, file: i64, with: i64) {
    let terms = ShareTerms {
        permissions: Permissions::READ,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    cloud
        .shares
        .create(owner, file, NewGrantee::User(with), terms)
        .await
        .expect("share");
}

#[laravel::test(app = support::app)]
async fn the_life_of_a_file_is_listed_newest_first(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud
        .files()
        .root(alice.user.id)
        .await
        .expect("root")
        .node
        .id;
    let file = put_file(&cloud, alice.user.id, root, "one").await;
    put_file(&cloud, alice.user.id, root, "two").await;
    let target = Target {
        parent_id: root,
        name: "final.txt".into(),
        is_overwrite: false,
    };
    cloud
        .files()
        .relocate(alice.user.id, file, target)
        .await
        .expect("rename");
    share_with(&cloud, alice.user.id, file, bob.user.id).await;
    acloud_core::testing::history::comment(&cloud, bob.user.id, file, "nice")
        .await
        .expect("comment");
    cloud
        .files()
        .trash(alice.user.id, file)
        .await
        .expect("trash");
    cloud
        .files()
        .restore(alice.user.id, file)
        .await
        .expect("restore");

    let expected = [
        "restored",
        "trashed",
        "commented",
        "shared",
        "renamed",
        "updated",
        "created",
    ];
    assert_eq!(kinds(&app, &alice, file).await, expected);
}

#[laravel::test(app = support::app)]
async fn strangers_see_no_activity_of_other_peoples_files(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let carol = support::member(&app, "carol", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let blob = store(&cloud, "secret").await;
    let file = cloud
        .files()
        .put(alice.user.id, Put::new(root.node.id, "secret.txt", blob))
        .await
        .expect("file")
        .entry
        .node
        .id;

    app.get(format!("/files/{file}/activity"))
        .acting_as(&carol)
        .header("accept", "application/json")
        .await
        .assert_not_found();
}
