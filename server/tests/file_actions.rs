#![expect(clippy::expect_used)]

use crate::files::upload;
use crate::support;
use acloud_core::Cloud;
use app::support::Account;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn made(app: &Application, account: &Account, name: &str) -> i64 {
    let created = upload(app, account, name, b"x".to_vec(), "").await;
    created.assert_created().json()["id"].as_i64().expect("id")
}

async fn act(app: &Application, account: &Account, request: Value) -> TestResponse {
    app.post("/files/actions")
        .acting_as(account)
        .from("/files")
        .header("x-inertia", "true")
        .json(request)
        .header("accept", "text/html, application/xhtml+xml")
        .await
}

async fn names(app: &Application, account: &Account) -> Vec<String> {
    let files = app.resolve::<Cloud>().await.files.clone();
    let root = files.root(account.user.id).await.expect("root").node.id;
    let children = files
        .children(account.user.id, root)
        .await
        .expect("children");
    let mut names: Vec<String> = children.into_iter().map(|entry| entry.name).collect();
    names.sort();
    names
}

#[laravel::test(app = support::app)]
async fn one_request_trashes_restores_and_deletes_several_files(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let ids = [
        made(&app, &alice, "a.txt").await,
        made(&app, &alice, "b.txt").await,
    ];

    act(&app, &alice, json!({ "action": "trash", "ids": ids }))
        .await
        .assert_redirect();
    assert!(names(&app, &alice).await.is_empty());

    act(&app, &alice, json!({ "action": "restore", "ids": ids }))
        .await
        .assert_redirect();
    assert_eq!(names(&app, &alice).await, ["a.txt", "b.txt"]);

    act(&app, &alice, json!({ "action": "trash", "ids": ids })).await;
    act(&app, &alice, json!({ "action": "purge", "ids": ids }))
        .await
        .assert_redirect();
    let files = app.resolve::<Cloud>().await.files.clone();
    let left = files.trashed(alice.user.id).await.expect("trash");
    assert!(left.is_empty());
}

#[laravel::test(app = support::app)]
async fn one_file_the_person_may_not_touch_stops_the_whole_request(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let own = made(&app, &alice, "own.txt").await;
    let other = made(&app, &bob, "other.txt").await;

    act(
        &app,
        &alice,
        json!({ "action": "trash", "ids": [own, other] }),
    )
    .await
    .assert_invalid_messages(&[(&format!("files.{other}"), "not_found")]);

    assert_eq!(names(&app, &alice).await, ["own.txt"]);
    assert_eq!(names(&app, &bob).await, ["other.txt"]);
}

#[laravel::test(app = support::app)]
async fn several_files_are_copied_under_given_names_and_moved_and_a_taken_name_is_named(
    app: Application,
) {
    let alice = support::member(&app, "alice", false).await;
    let ids = [
        made(&app, &alice, "a.txt").await,
        made(&app, &alice, "b.txt").await,
    ];
    let files = app.resolve::<Cloud>().await.files.clone();
    let root = files.root(alice.user.id).await.expect("root").node.id;
    let folder = files.create_dir(alice.user.id, root, "kept").await;
    let folder = folder.expect("folder").node.id;

    let copies = json!({
        "action": "copy", "ids": ids, "parentId": root,
        "names": ["a copy.txt", "a.txt"]
    });
    act(&app, &alice, copies)
        .await
        .assert_invalid_messages(&[(&format!("files.{}", ids[1]), "already_exists")]);
    assert_eq!(
        names(&app, &alice).await,
        ["a copy.txt", "a.txt", "b.txt", "kept"]
    );

    act(
        &app,
        &alice,
        json!({ "action": "move", "ids": ids, "parentId": folder }),
    )
    .await
    .assert_redirect();
    assert_eq!(names(&app, &alice).await, ["a copy.txt", "kept"]);
}
