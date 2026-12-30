#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::testing::aging::expire_share;
use acloud_core::testing::notices::{listed, unread};
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test(app = support::app)]
async fn password_protected_links_open_only_after_unlocking(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let folder = cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Pictures")
        .await
        .expect("folder");

    let created = app
        .post(format!("/files/{}/shares", folder.node.id))
        .acting_as(&alice)
        .json(json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": "link-password-1"}))
        .await;
    created.assert_created();
    let url = created.json()["grantee"]["url"]
        .as_str()
        .expect("url")
        .to_owned();
    let token = url.rsplit('/').next().expect("token").to_owned();

    let locked = app.get(format!("/s/{token}")).await;
    locked
        .assert_ok()
        .assert_inertia()
        .component("public/Share")
        .equals("share.needsPassword", true);
    app.get(format!("/s/{token}/folders/{}", folder.node.id))
        .with_cookies_from(&locked)
        .await
        .assert_forbidden();

    app.post(format!("/s/{token}/unlock"))
        .with_cookies_from(&locked)
        .from(&format!("/s/{token}"))
        .form([("password", "wrong password")])
        .await
        .assert_invalid(&["password"]);
    let unlocked = app
        .post(format!("/s/{token}/unlock"))
        .with_cookies_from(&locked)
        .json(json!({"password": "link-password-1"}))
        .await;
    unlocked.assert_redirect_to(format!("/s/{token}"));

    app.get(format!("/s/{token}"))
        .with_cookies_from(&unlocked)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("share.needsPassword", false)
        .has("view.folder");

    let id = created.json()["id"].as_i64().expect("id");
    a_new_password_locks_it_again(&app, &alice, (id, &token), &unlocked).await;
}

async fn a_new_password_locks_it_again(
    app: &Application,
    alice: &app::support::Account,
    (id, token): (i64, &str),
    unlocked: &laravel::testing::TestResponse,
) {
    app.put(format!("/shares/{id}"))
        .acting_as(alice)
        .json(json!({"role": "viewer", "expiresAt": null, "password": {"kind": "set", "password": "link-password-2"}}))
        .await
        .assert_ok();

    app.get(format!("/s/{token}"))
        .with_cookies_from(unlocked)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("share.needsPassword", true);
}

#[laravel::test(app = support::app)]
async fn shares_are_listed_updated_and_removed_by_their_owner_only(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    let folder = cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Team")
        .await
        .expect("folder");

    let created = app
        .post(format!("/files/{}/shares", folder.node.id))
        .acting_as(&alice)
        .json(json!({"grantee": {"kind": "user", "id": bob.user.id}, "role": "editor", "expiresAt": null, "password": null}))
        .await;
    created
        .assert_created()
        .assert_json(json!({"role": "editor"}));
    let id = created.json()["id"].as_i64().expect("id");

    app.get(format!("/files/{}/shares", folder.node.id))
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_json(json!([{"id": id}]));
    app.delete(format!("/shares/{id}"))
        .acting_as(&bob)
        .header("accept", "application/json")
        .await
        .assert_client_error();
    app.delete(format!("/shares/{id}"))
        .acting_as(&alice)
        .await
        .assert_no_content();
}

async fn shared_folder(app: &Application, owner: &app::support::Account) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(owner.user.id).await.expect("root");
    cloud
        .files()
        .create_dir(owner.user.id, root.node.id, "Pictures")
        .await
        .expect("folder")
        .node
        .id
}

async fn share_with(app: &Application, owner: &app::support::Account, folder: i64, grantee: Value) {
    app.post(format!("/files/{folder}/shares"))
        .acting_as(owner)
        .json(json!({"grantee": grantee, "role": "viewer", "expiresAt": null}))
        .await
        .assert_created();
}

#[laravel::test(app = support::app)]
async fn sharing_with_a_person_notifies_that_person(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let folder = shared_folder(&app, &alice).await;

    share_with(
        &app,
        &alice,
        folder,
        json!({"kind": "user", "id": bob.user.id}),
    )
    .await;

    let seen = listed(&cloud.base, bob.user.id, None).await.expect("bob");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].app, "files");
    assert_eq!(seen[0].href, Some(format!("/files/folders/{folder}")));
    assert!(seen[0].title.contains("alice"));
}

#[laravel::test(app = support::app)]
async fn links_and_bystanders_cause_no_notification(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let carol = support::member(&app, "carol", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let folder = shared_folder(&app, &alice).await;

    share_with(&app, &alice, folder, json!({"kind": "link"})).await;

    assert_eq!(unread(&cloud.base, alice.user.id).await.expect("alice"), 0);
    assert_eq!(unread(&cloud.base, carol.user.id).await.expect("carol"), 0);
}

#[laravel::test(app = support::app)]
async fn a_link_stops_working_when_the_expiry_set_later_has_passed(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let folder = shared_folder(&app, &alice).await;
    let created = app
        .post(format!("/files/{folder}/shares"))
        .acting_as(&alice)
        .json(json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": null}))
        .await;
    created.assert_created();
    let id = created.json()["id"].as_i64().expect("id");
    let token = created.json()["grantee"]["url"]
        .as_str()
        .expect("url")
        .rsplit('/')
        .next()
        .expect("token")
        .to_owned();
    app.get(format!("/s/{token}")).await.assert_ok();

    let later = acloud_base::secret::unix_now() + 3600;
    app.put(format!("/shares/{id}"))
        .acting_as(&alice)
        .json(json!({"role": "viewer", "expiresAt": later, "password": {"kind": "keep"}}))
        .header("accept", "application/json")
        .await
        .assert_ok();
    app.get(format!("/s/{token}")).await.assert_ok();

    let cloud = app.resolve::<Cloud>().await;
    expire_share(&cloud.db, id).await.expect("expired");
    app.get(format!("/s/{token}")).await.assert_not_found();
}

#[laravel::test(app = support::app)]
async fn thumbnails_of_a_link_do_not_wait_for_transfers(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let folder = shared_folder(&app, &alice).await;
    let created = app
        .post(format!("/files/{folder}/shares"))
        .acting_as(&alice)
        .json(json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": null}))
        .await;
    created.assert_created();
    let url = created.json()["grantee"]["url"].clone();
    let token = url.as_str().and_then(|url| url.rsplit('/').next());
    let thumbnail = format!("/s/{}/files/9000000000/thumbnail", token.expect("token"));
    let transfers = app.resolve::<Cloud>().await.transfers.clone();
    let mut held = Vec::new();
    for address in ["unknown", "127.0.0.1"] {
        while let Ok(guard) = transfers.acquire(None, address) {
            held.push(guard);
        }
    }

    assert!(!held.is_empty());
    let answer = app.get(&thumbnail).await;
    answer.assert_not_found();
    answer.assert_header("x-ratelimit-limit", "1200");
}

async fn told(app: &Application, person: i64) -> Vec<String> {
    let cloud = app.resolve::<Cloud>().await;
    let notices = listed(&cloud.base, person, None).await.expect("notices");
    notices.into_iter().map(|notice| notice.title).collect()
}

async fn folder(app: &Application, owner: i64, name: &str) -> i64 {
    let files = app.resolve::<Cloud>().await.files();
    let root = files.root(owner).await.expect("root").node.id;
    let made = files.create_dir(owner, root, name).await;
    made.expect("folder").node.id
}

#[laravel::test(app = support::app)]
async fn who_is_given_a_folder_on_the_page_is_told_once_and_not_of_changes(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let folder = folder(&app, alice.user.id, "Page").await;
    let to_bob = json!({"grantee": {"kind": "user", "id": bob.user.id}, "role": "viewer"});
    let link = json!({"grantee": {"kind": "link"}, "role": "viewer"});
    let changed = json!({"role": "editor", "expiresAt": null, "password": {"kind": "keep"}});

    let shares = format!("/files/{folder}/shares");
    let made = app.post(&shares).acting_as(&alice).json(to_bob).await;
    app.post(&shares).acting_as(&alice).json(link).await;
    app.put(format!("/shares/{}", made.json()["id"]))
        .acting_as(&alice)
        .json(changed)
        .await
        .assert_ok();

    let expected = format!("{} shared Page with you", alice.user.display_name);
    assert_eq!(told(&app, bob.user.id).await, [expected]);
    assert!(told(&app, alice.user.id).await.is_empty());
}

#[laravel::test(app = support::app)]
async fn who_is_given_a_folder_by_a_nextcloud_client_is_told_once(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    folder(&app, alice.user.id, "Client").await;
    let secret = support::app_password(&app, &alice).await;

    app.post("/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json")
        .header("authorization", support::basic("alice", &secret))
        .form([
            ("path", "/Client"),
            ("shareType", "0"),
            ("shareWith", "bob"),
        ])
        .await
        .assert_ok();

    let expected = format!("{} shared Client with you", alice.user.display_name);
    assert_eq!(told(&app, bob.user.id).await, [expected]);
}

#[laravel::test(app = support::app)]
async fn an_upload_into_a_folder_one_may_only_read_stores_nothing(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let folder = shared_folder(&app, &alice).await;
    let grantee = json!({"kind": "user", "id": bob.user.id});
    share_with(&app, &alice, folder, grantee).await;
    let cloud = app.resolve::<Cloud>().await;
    let staging = cloud.blobs.staging_directory();
    let root = staging.parent().expect("a folder").to_path_buf();
    let before = files_below(&root);

    app.put(format!("/files?parentId={folder}&name=new.txt"))
        .acting_as(&bob)
        .body("stored before anybody asked")
        .await
        .assert_forbidden();

    assert_eq!(files_below(&root), before);
}

fn files_below(folder: &std::path::Path) -> usize {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|found| match found.path().is_dir() {
            true => files_below(&found.path()),
            false => 1,
        })
        .sum()
}
