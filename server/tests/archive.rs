#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::files::Permissions;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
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

#[laravel::test(app = support::app)]
async fn a_zip_names_the_files_it_leaves_out_because_they_may_not_be_read(app: Application) {
    let alice = support::member(&app, "alice", true).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let theirs = cloud.files.root(alice.user.id).await.expect("root");
    let own = cloud.files.root(bob.user.id).await.expect("root");
    let secret = put(&cloud, alice.user.id, theirs.node.id, "a.txt", "private").await;
    let mine = put(&cloud, bob.user.id, own.node.id, "b.txt", "my words").await;
    let terms = ShareTerms {
        permissions: Permissions::VIEWER,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    let to_bob = NewGrantee::User(bob.user.id);
    let shared = cloud.shares.create(alice.user.id, secret, to_bob, terms);
    shared.await.expect("share");
    let rule = RuleFields {
        name: "Only managers read".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::RoleBelow("full".to_owned()),
        enabled: true,
    };
    let made = cloud.iam.create_rule(alice.user.id, &rule).await;
    made.expect("rule");

    let both = app
        .get(format!("/files/archive?ids={secret},{mine}"))
        .acting_as(&bob)
        .await;
    both.assert_ok();
    let zip = both.text();
    assert!(zip.contains("my words") && !zip.contains("private"));
    assert!(zip.contains("Not included.txt") && zip.contains("a.txt"));
    app.get(format!("/files/archive?ids={secret}"))
        .acting_as(&bob)
        .await
        .assert_forbidden();
}
