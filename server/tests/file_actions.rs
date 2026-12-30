#![expect(clippy::expect_used)]

use crate::files::upload;
use crate::support;
use acloud_core::Cloud;
use acloud_core::testing::aging::refuse_deleting;
use acloud_core::testing::groups;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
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
    let files = app.resolve::<Cloud>().await.files();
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
        .assert_valid(&[]);
    assert!(names(&app, &alice).await.is_empty());

    act(&app, &alice, json!({ "action": "restore", "ids": ids }))
        .await
        .assert_valid(&[]);
    assert_eq!(names(&app, &alice).await, ["a.txt", "b.txt"]);

    act(&app, &alice, json!({ "action": "trash", "ids": ids })).await;
    act(&app, &alice, json!({ "action": "purge", "ids": ids }))
        .await
        .assert_valid(&[]);
    let files = app.resolve::<Cloud>().await.files();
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
    let files = app.resolve::<Cloud>().await.files();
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
    .assert_valid(&[]);
    assert_eq!(names(&app, &alice).await, ["a copy.txt", "kept"]);
}

async fn folder_with_a_file(app: &Application, account: &Account) -> (i64, i64) {
    let files = app.resolve::<Cloud>().await.files();
    let root = files.root(account.user.id).await.expect("root").node.id;
    let folder = files.create_dir(account.user.id, root, "folder").await;
    let folder = folder.expect("folder").node.id;
    let deeper = files.create_dir(account.user.id, folder, "deeper").await;
    let file = made(app, account, "inside.txt").await;
    let target = acloud_core::testing::filing::Target {
        parent_id: deeper.expect("deeper").node.id,
        name: "inside.txt".to_owned(),
        is_overwrite: false,
    };
    let moved = files.relocate(account.user.id, file, target).await;
    moved.expect("moved");
    (folder, file)
}

#[laravel::test(app = support::app)]
async fn a_file_chosen_together_with_its_folder_goes_with_it(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let files = app.resolve::<Cloud>().await.files();
    let root = files.root(alice.user.id).await.expect("root").node.id;
    let (folder, file) = folder_with_a_file(&app, &alice).await;
    let place = files.create_dir(alice.user.id, root, "place").await;
    let place = place.expect("place").node.id;
    let both = json!([folder, file]);

    let copy =
        json!({ "action": "copy", "ids": both, "parentId": place, "names": ["copy", "loose.txt"] });
    act(&app, &alice, copy).await.assert_valid(&[]);
    let inside = files.children(alice.user.id, place).await.expect("copies");
    assert_eq!(inside.len(), 1);

    let to_place = json!({ "action": "move", "ids": both, "parentId": place });
    act(&app, &alice, to_place).await.assert_valid(&[]);
    let inside = files.children(alice.user.id, place).await.expect("moved");
    assert_eq!(inside.len(), 2);
}

#[laravel::test(app = support::app)]
async fn a_folder_and_a_file_inside_are_both_starred_and_trashed_as_one(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let files = app.resolve::<Cloud>().await.files();
    let (folder, file) = folder_with_a_file(&app, &alice).await;
    let both = json!([folder, file]);

    act(&app, &alice, json!({ "action": "star", "ids": both })).await;
    let starred = files.starred(alice.user.id).await.expect("starred");
    assert_eq!(starred.len(), 2);

    act(&app, &alice, json!({ "action": "trash", "ids": both }))
        .await
        .assert_valid(&[]);
    let binned = files.trashed(alice.user.id).await.expect("trash");
    assert_eq!(binned.len(), 1);
}

#[laravel::test(app = support::app)]
async fn a_file_deleted_for_good_together_with_its_folder_is_no_error(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let (folder, file) = folder_with_a_file(&app, &alice).await;
    act(&app, &alice, json!({ "action": "trash", "ids": [file] })).await;
    act(&app, &alice, json!({ "action": "trash", "ids": [folder] })).await;

    let both = json!({ "action": "purge", "ids": [folder, file] });
    act(&app, &alice, both).await.assert_valid(&[]);

    let files = app.resolve::<Cloud>().await.files();
    let left = files.trashed(alice.user.id).await.expect("trash");
    assert!(left.is_empty());
}

#[laravel::test(app = support::app)]
async fn an_error_of_the_database_leaves_the_files_after_it_alone(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let mut ids = Vec::new();
    for name in ["a.txt", "b.txt", "c.txt"] {
        ids.push(made(&app, &alice, name).await);
    }
    act(&app, &alice, json!({ "action": "trash", "ids": ids })).await;
    let cloud = app.resolve::<Cloud>().await;
    let refusing = refuse_deleting(&cloud.owner, "nodes", ids[1]).await;
    refusing.expect("the trigger");

    act(&app, &alice, json!({ "action": "purge", "ids": ids }))
        .await
        .assert_status(500);

    let left = cloud.files().trashed(alice.user.id).await.expect("trash");
    let mut left: Vec<i64> = left.into_iter().map(|entry| entry.node.id).collect();
    left.sort_unstable();
    assert_eq!(left, ids[1..]);
}

async fn trashed(app: &Application, account: &Account, ids: &[i64]) -> TestResponse {
    app.post("/files/actions")
        .acting_as(account)
        .from("/files")
        .json(json!({ "action": "trash", "ids": ids }))
        .follow_redirects()
        .await
}

struct Borrowed {
    ada: Account,
    ben: Account,
    of_ada: Vec<i64>,
    own: i64,
    in_team: i64,
}

async fn borrowed(app: &Application) -> Borrowed {
    let ada = support::member(app, "ada", false).await;
    let ben = support::member(app, "ben", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let files = cloud.files();
    let root = files.root(ada.user.id).await.expect("root").node.id;
    let plans = files.create_dir(ada.user.id, root, "Plans").await;
    let plans = plans.expect("plans").node.id;
    let terms = Terms {
        permissions: Permissions::ALL,
        expires_at: None,
        password: None,
    };
    let with = Grantee::Person(ben.user.id);
    let shared = cloud.shares().create(ada.user.id, plans, with, terms).await;
    shared.expect("a share");
    let mut of_ada = Vec::new();
    for name in ["one", "two"] {
        let made = files.create_dir(ben.user.id, plans, name).await;
        of_ada.push(made.expect("a folder in the share").node.id);
    }
    let own = made(app, &ben, "own.txt").await;
    let team = cloud.teams.create("Crew", None).await.expect("a team");
    let crew = groups::create(&cloud, "crew").await.expect("a group").id;
    groups::set_members(&cloud, crew, &[ben.user.id])
        .await
        .expect("a member");
    let given = cloud.teams.set_group(team.id, crew, Permissions::ALL);
    given.await.expect("rights");
    let in_team = files.create_dir(ben.user.id, team.node_id, "notes").await;
    let in_team = in_team.expect("a team folder").node.id;

    Borrowed {
        ada,
        ben,
        of_ada,
        own,
        in_team,
    }
}

#[laravel::test(app = support::app)]
async fn a_delete_says_whether_it_can_be_undone_and_else_whose_trash_it_went_to(app: Application) {
    let Borrowed {
        ada,
        ben,
        of_ada,
        own,
        in_team,
    } = borrowed(&app).await;

    for (ids, restorable, owner) in [
        (vec![of_ada[0]], false, json!("ada")),
        (vec![own], true, Value::Null),
        (vec![in_team], true, Value::Null),
    ] {
        trashed(&app, &ben, &ids)
            .await
            .assert_ok()
            .assert_inertia()
            .flash("trashed.restorable", restorable)
            .flash("trashed.owner", owner);
    }
    trashed(&app, &ada, &[of_ada[1]])
        .await
        .assert_ok()
        .assert_inertia()
        .flash("trashed.restorable", true);
}
