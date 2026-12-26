#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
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

    let soon = acloud_base::secret::unix_now() + 2;
    app.put(format!("/shares/{id}"))
        .acting_as(&alice)
        .json(json!({"role": "viewer", "expiresAt": soon, "password": {"kind": "keep"}}))
        .header("accept", "application/json")
        .await
        .assert_ok();
    app.get(format!("/s/{token}")).await.assert_ok();

    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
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
