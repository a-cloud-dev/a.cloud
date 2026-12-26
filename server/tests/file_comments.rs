#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::files::Permissions;
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::notices::listed;
use laravel::testing::prelude::*;

async fn shared_file(app: &Application, owner: i64, with: i64) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(owner).await.expect("root");
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from("x"))]);
    let blob = cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .expect("blob")
        .0;
    let file = cloud
        .files
        .put(
            owner,
            acloud_core::files::Put::new(root.node.id, "plan.txt", blob),
        )
        .await
        .expect("file")
        .entry
        .node
        .id;
    cloud
        .shares
        .create(
            owner,
            file,
            NewGrantee::User(with),
            ShareTerms {
                permissions: Permissions::VIEWER,
                expires_at: None,
                password: PasswordChange::Keep,
            },
        )
        .await
        .expect("share");

    file
}

#[laravel::test(app = support::app)]
async fn people_with_access_comment_and_the_others_are_told(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let file = shared_file(&app, alice.user.id, bob.user.id).await;

    let posted = app
        .post(format!("/files/{file}/comments"))
        .acting_as(&bob)
        .json(serde_json::json!({ "body": "  Looks good  " }))
        .header("accept", "application/json")
        .await;
    posted.assert_ok();
    assert_eq!(posted.json()["body"], "Looks good");
    assert_eq!(posted.json()["canDelete"], true);

    assert_eq!(told_count(&app, alice.user.id).await, 1);
    assert_eq!(told_count(&app, bob.user.id).await, 0);

    let listed = app
        .get(format!("/files/{file}/comments"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    assert_eq!(listed.json().as_array().expect("comments").len(), 1);
    assert_eq!(listed.json()[0]["canDelete"], true);
}

#[laravel::test(app = support::app)]
async fn the_notification_names_the_app_and_the_kind(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let file = shared_file(&app, alice.user.id, bob.user.id).await;
    app.post(format!("/files/{file}/comments"))
        .acting_as(&bob)
        .json(serde_json::json!({ "body": "hi" }))
        .header("accept", "application/json")
        .await
        .assert_ok();
    let cloud = app.resolve::<Cloud>().await;
    let told = listed(&cloud.base, alice.user.id, None)
        .await
        .expect("list");
    assert_eq!(
        (told[0].app.as_str(), told[0].kind.as_str()),
        ("files", "comment")
    );
}

async fn told_count(app: &Application, user: i64) -> usize {
    let cloud = app.resolve::<Cloud>().await;
    listed(&cloud.base, user, None).await.expect("list").len()
}

#[laravel::test(app = support::app)]
async fn strangers_cannot_read_or_write_comments_and_only_author_or_owner_delete(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let carol = support::member(&app, "carol", false).await;
    let file = shared_file(&app, alice.user.id, bob.user.id).await;
    let comment = app
        .post(format!("/files/{file}/comments"))
        .acting_as(&bob)
        .json(serde_json::json!({ "body": "hello" }))
        .header("accept", "application/json")
        .await
        .json()["id"]
        .as_i64()
        .expect("id");

    app.get(format!("/files/{file}/comments"))
        .acting_as(&carol)
        .header("accept", "application/json")
        .await
        .assert_not_found();
    app.post(format!("/files/{file}/comments"))
        .acting_as(&carol)
        .json(serde_json::json!({ "body": "let me in" }))
        .header("accept", "application/json")
        .await
        .assert_not_found();
    app.delete(format!("/files/{file}/comments/{comment}"))
        .acting_as(&carol)
        .header("accept", "application/json")
        .await
        .assert_not_found();
    app.delete(format!("/files/{file}/comments/{comment}"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok();
    let left = app
        .get(format!("/files/{file}/comments"))
        .acting_as(&bob)
        .header("accept", "application/json")
        .await;
    assert!(left.json().as_array().expect("comments").is_empty());
}
