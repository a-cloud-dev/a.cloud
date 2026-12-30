#![expect(clippy::expect_used)]

use crate::support;
use std::io::Cursor;

use acloud_core::Cloud;
use laravel::testing::prelude::*;

fn rejected(response: &laravel::testing::TestResponse, field: &str) {
    response.assert_status(422);
    assert_eq!(response.json()["field"], field);
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbImage::from_pixel(width, height, image::Rgb([200, 30, 30]))
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode");
    out
}

fn settings(overrides: serde_json::Value) -> serde_json::Value {
    let mut base = json!({
        "name": "Acme Cloud",
        "language": "de",
        "startPage": "home",
        "linksEnabled": true,
        "linkExpiryDays": 0,
        "linkPasswordRequired": false,
        "nextcloudClients": true
    });
    base.as_object_mut()
        .expect("object")
        .extend(overrides.as_object().expect("object").clone());
    base
}

#[laravel::test(app = support::app)]
async fn only_administrators_change_the_instance_and_every_page_carries_it(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;

    app.put("/admin/settings")
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(settings(json!({})))
        .await
        .assert_forbidden();
    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(settings(json!({})))
        .await
        .assert_redirect();
    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Settings")
        .equals("settings.name", "Acme Cloud")
        .equals("settings.language", "de");
    app.get("/account")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("instance.name", "Acme Cloud")
        .equals("instance.language", "de");
    rejected(
        &app.put("/admin/settings")
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .json(settings(json!({"name": "  "})))
            .await,
        "name",
    );
}

async fn shared_folder_path(cloud: &Cloud, owner: i64) -> String {
    let root = cloud.files().root(owner).await.expect("root");
    let folder = cloud
        .files()
        .create_dir(owner, root.node.id, "Pictures")
        .await
        .expect("folder");
    format!("/files/{}/shares", folder.node.id)
}

async fn has_sharing_rule(cloud: &Cloud, admin: i64) -> bool {
    let rules = cloud.iam.list_rules(&cloud.by(admin)).await.expect("rules");
    rules
        .iter()
        .any(|rule| rule.name == "External sharing is off")
}

#[laravel::test(app = support::app)]
async fn switching_links_off_blocks_them_through_an_iam_rule(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let path = shared_folder_path(&cloud, alice.user.id).await;
    let link =
        json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": null});

    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(settings(json!({"linksEnabled": false})))
        .await
        .assert_redirect();
    app.post(&path)
        .acting_as(&alice)
        .with_session(crate::support::confirmed())
        .json(link)
        .await
        .assert_forbidden();
    assert!(has_sharing_rule(&cloud, admin.user.id).await);
}

#[laravel::test(app = support::app)]
async fn the_sharing_policy_fills_in_the_terms_of_new_links(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let path = shared_folder_path(&cloud, alice.user.id).await;
    let link =
        json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": null});

    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(settings(
            json!({"linkPasswordRequired": true, "linkExpiryDays": 7}),
        ))
        .await
        .assert_redirect();
    assert!(!has_sharing_rule(&cloud, admin.user.id).await);
    rejected(
        &app.post(&path)
            .acting_as(&alice)
            .with_session(crate::support::confirmed())
            .json(link)
            .await,
        "password",
    );
    let created = app
        .post(&path)
        .acting_as(&alice).with_session(crate::support::confirmed())
        .json(json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": "link-password-1"}))
        .await;
    created.assert_created();
    assert!(created.json()["expiresAt"].as_i64().is_some());

    let share = format!("/shares/{}", created.json()["id"]);
    let change = |password: &str| json!({"role": "viewer", "expiresAt": null, "password": {"kind": password}});
    rejected(
        &app.put(&share)
            .acting_as(&alice)
            .with_session(crate::support::confirmed())
            .json(change("clear"))
            .header("accept", "application/json")
            .await,
        "password",
    );
    let kept = app
        .put(&share)
        .acting_as(&alice)
        .with_session(crate::support::confirmed())
        .json(change("keep"))
        .header("accept", "application/json")
        .await;
    kept.assert_ok();
    assert!(kept.json()["expiresAt"].as_i64().is_some());
}

#[laravel::test(app = support::app)]
async fn the_logo_is_validated_reencoded_and_served_publicly(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;

    app.get("/instance/logo").await.assert_not_found();
    app.post("/admin/settings/logo")
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .body(png(40, 40))
        .await
        .assert_forbidden();
    rejected(
        &app.post("/admin/settings/logo")
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .header("accept", "application/json")
            .body("<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>")
            .await,
        "logo",
    );
    app.post("/admin/settings/logo")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .body(png(900, 300))
        .await
        .assert_no_content();
    let served = app.get("/instance/logo").await;
    served.assert_ok();
    served.assert_header("content-type", "image/png");
    let cloud = app.resolve::<Cloud>().await;
    let stored = cloud.instance.logo().await.expect("logo").expect("stored");
    let decoded = image::load_from_memory(&stored.bytes).expect("decode");
    assert_eq!((decoded.width(), decoded.height()), (512, 171));
    app.delete("/admin/settings/logo")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_redirect();
    app.get("/instance/logo").await.assert_not_found();
}
