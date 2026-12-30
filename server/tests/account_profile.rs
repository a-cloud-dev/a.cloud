#![expect(clippy::expect_used)]

use crate::support;
use std::collections::BTreeMap;
use std::io::Cursor;

use acloud_base::notices::Notice;
use acloud_core::Cloud;
use acloud_core::testing::notices::tell;
use acloud_core::testing::plugin_fill::installed_stub;
use acloud_rights::{Call as Invocation, Principal, identity};
use app::support::Account;
use laravel::testing::prelude::*;

fn rejected(response: &laravel::testing::TestResponse, field: &str) {
    response.assert_status(422);
    assert_eq!(response.json()["field"], field);
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbImage::from_pixel(width, height, image::Rgb([20, 90, 200]))
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode");
    out
}

#[laravel::test(app = support::app)]
async fn avatars_are_cropped_square_written_only_by_their_owner_and_read_by_signed_in_people(
    app: Application,
) {
    let root = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;

    app.post("/account/avatar")
        .acting_as(&mia)
        .body(png(600, 300))
        .await
        .assert_no_content();
    let stored = cloud
        .profiles
        .avatar(mia.user.id)
        .await
        .expect("read")
        .expect("stored");
    let decoded = image::load_from_memory(&stored.png).expect("decode");
    assert_eq!((decoded.width(), decoded.height()), (256, 256));
    assert!(
        cloud
            .profiles
            .avatar(root.user.id)
            .await
            .expect("read")
            .is_none()
    );

    let shown = app
        .get(format!("/avatars/{}", mia.user.id))
        .acting_as(&root)
        .await;
    shown.assert_ok();
    shown.assert_header("content-type", "image/png");
    app.get(format!("/avatars/{}", root.user.id))
        .acting_as(&mia)
        .await
        .assert_not_found();
    app.get(format!("/avatars/{}", mia.user.id))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test(app = support::app)]
async fn svg_avatars_are_refused_and_the_owner_can_remove_theirs(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;

    app.post("/account/avatar")
        .acting_as(&mia)
        .body(png(64, 64))
        .await
        .assert_no_content();
    rejected(
        &app.post("/account/avatar")
            .acting_as(&mia)
            .header("accept", "application/json")
            .body("<svg xmlns='http://www.w3.org/2000/svg'/>")
            .await,
        "avatar",
    );
    app.delete("/account/avatar")
        .acting_as(&mia)
        .await
        .assert_redirect();
    assert!(
        cloud
            .profiles
            .avatar(mia.user.id)
            .await
            .expect("read")
            .is_none()
    );
}

#[laravel::test(app = support::app)]
async fn the_profile_keeps_name_email_and_time_zone_and_refuses_unknown_zones(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;

    app.put("/account/profile")
        .acting_as(&mia)
        .json(json!({"displayName": "Mia Meyer", "email": "mia@example.org", "timeZone": "Europe/Berlin"}))
        .await
        .assert_redirect();
    app.get("/account")
        .acting_as(&support::as_stored(&app, &mia).await)
        .await
        .assert_inertia()
        .component("account/Profile")
        .equals("profile.timeZone", "Europe/Berlin")
        .equals("profile.canEditIdentity", true)
        .equals("me.timeZone", "Europe/Berlin");
    let reloaded = cloud.users.credentials(mia.user.id).await.expect("user");
    assert_eq!(reloaded.user.display_name, "Mia Meyer");
    assert_eq!(reloaded.user.email.as_deref(), Some("mia@example.org"));
    rejected(
        &app.put("/account/profile")
        .acting_as(&mia)
        .json(json!({"displayName": "Mia Meyer", "email": "mia@example.org", "timeZone": "Mars/Olympus"}))
            .await,
        "timeZone",
    );
    rejected(
        &app.put("/account/profile")
            .acting_as(&mia)
            .json(json!({"displayName": "", "email": null, "timeZone": ""}))
            .await,
        "displayName",
    );
}

#[laravel::test(app = support::app)]
async fn switched_off_apps_stay_out_of_the_notification_feed(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    tell(
        &cloud.base,
        mia.user.id,
        &Notice {
            app: "files",
            kind: "comment",
            title: "Planning",
            details: BTreeMap::new(),
            href: None,
        },
    )
    .await
    .expect("push");
    let before = app::support::notification_feed::feed(&cloud, mia.user.id, "en")
        .await
        .expect("feed");
    assert!(before.items.iter().any(|item| item.app == "files"));

    app.put("/account/notifications")
        .acting_as(&mia)
        .json(json!({"app": "files", "enabled": false}))
        .await
        .assert_redirect();
    let after = app::support::notification_feed::feed(&cloud, mia.user.id, "en")
        .await
        .expect("feed");
    assert!(after.items.iter().all(|item| item.app != "files"));
    rejected(
        &app.put("/account/notifications")
            .acting_as(&mia)
            .json(json!({"app": "teapot", "enabled": false}))
            .await,
        "app",
    );
}

#[laravel::test(app = support::app)]
async fn the_data_export_is_a_zip_for_the_signed_in_person_and_is_rate_limited(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    app.get("/account/export.zip")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    for _ in 0..3 {
        let response = app.get("/account/export.zip").acting_as(&mia).await;
        response.assert_ok();
        response.assert_header("content-type", "application/zip");
        assert!(response.text().starts_with("PK"));
    }
    app.get("/account/export.zip")
        .acting_as(&mia)
        .await
        .assert_status(429);
}

#[laravel::test(app = support::app)]
async fn deleting_your_account_needs_the_password_keeps_the_data_for_the_grace_period_and_spares_the_last_admin(
    app: Application,
) {
    let root = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;

    rejected(
        &app.delete("/account")
            .acting_as(&mia)
            .json(json!({"password": "not-the-password"}))
            .await,
        "password",
    );
    app.delete("/account")
        .acting_as(&root)
        .json(json!({"password": support::PASSWORD}))
        .await
        .assert_client_error();
    assert!(cloud.users.credentials(root.user.id).await.is_ok());

    app.delete("/account")
        .acting_as(&mia)
        .json(json!({"password": support::PASSWORD}))
        .await
        .assert_redirect();
    let deleted = cloud.users.deleted().await.expect("deleted");
    assert!(deleted.iter().any(|account| account.user.id == mia.user.id));
    assert!(
        cloud
            .users
            .verify_password("mia", support::PASSWORD)
            .await
            .is_err()
    );
}

async fn seen_by_apps(cloud: &Cloud, user: i64) -> identity::Actor {
    let probe = installed_stub(&cloud.db, "probe").await;
    probe.expect("an installed app");
    let invocation = Invocation {
        scope: "default".to_owned(),
        generation: 1,
        tenant: "default".to_owned(),
        plugin: "probe".to_owned(),
        digest: "0".repeat(64),
        principal: Principal::User(user),
        agent_key: None,
        is_unattended: false,
    };
    let actor = identity::actor(&cloud.known_rights, &invocation, &mut None).await;
    actor.expect("the actor")
}

#[laravel::test(app = support::app)]
async fn the_language_a_person_reads_in_is_kept_for_what_apps_say_to_them(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    for (cookie, accepted, kept) in [
        (None, None, None),
        (None, Some("de-CH,de;q=0.9"), Some("de")),
        (Some("acloud.locale=en"), Some("de-DE"), Some("en")),
        (Some("a=1; acloud.locale=de"), Some("en-US"), Some("de")),
        (None, None, Some("de")),
    ] {
        let mut request = app.get("/files").acting_as(&mia);
        for (name, value) in [("cookie", cookie), ("accept-language", accepted)] {
            if let Some(value) = value {
                request = request.header(name, value);
            }
        }
        request.await.assert_ok();
        let actor = seen_by_apps(&cloud, mia.user.id).await;
        assert_eq!(actor.language.as_deref(), kept);
    }
}

async fn shows_the_zone(app: &Application, person: &Account, zone: &str) {
    app.get("/account")
        .acting_as(&support::as_stored(app, person).await)
        .await
        .assert_inertia()
        .equals("profile.timeZone", zone)
        .equals("me.timeZone", zone);
}

#[laravel::test(app = support::app)]
async fn the_zone_of_the_browser_is_kept_while_there_is_none_and_apps_get_it_at_once(
    app: Application,
) {
    let mia = support::member(&app, "mia", false).await;
    let ben = support::member(&app, "ben", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let tell = |zone: &str| {
        app.put("/account/time-zone")
            .acting_as(&mia)
            .json(json!({ "timeZone": zone }))
    };

    for unknown in ["Mars/Olympus", ""] {
        rejected(&tell(unknown).await, "timeZone");
        assert_eq!(seen_by_apps(&cloud, mia.user.id).await.time_zone, None);
    }
    for (told, kept) in [
        ("Europe/Berlin", "Europe/Berlin"),
        ("Asia/Tokyo", "Europe/Berlin"),
    ] {
        tell(told).await.assert_no_content();
        let actor = seen_by_apps(&cloud, mia.user.id).await;
        assert_eq!(actor.time_zone.as_deref(), Some(kept));
    }
    shows_the_zone(&app, &mia, "Europe/Berlin").await;
    assert_eq!(seen_by_apps(&cloud, ben.user.id).await.time_zone, None);
}

fn confirmed_now() -> serde_json::Value {
    let at = acloud_base::secret::unix_now();
    serde_json::json!({ "identity": { "confirmed": at } })
}

#[laravel::test(app = support::app)]
async fn under_single_sign_on_only_deleting_your_account_asks_who_you_are_instead_of_a_password(
    app: Application,
) {
    support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .identity
        .policy
        .set_sso_only(true)
        .await
        .expect("policy");

    rejected(
        &app.delete("/account")
            .acting_as(&mia)
            .json(json!({"username": "mia"}))
            .await,
        "confirmation",
    );
    rejected(
        &app.delete("/account")
            .acting_as(&mia)
            .with_session(confirmed_now())
            .json(json!({"username": "somebody"}))
            .await,
        "username",
    );
    app.delete("/account")
        .acting_as(&mia)
        .with_session(confirmed_now())
        .json(json!({"username": "mia"}))
        .await
        .assert_redirect();
    let deleted = cloud.users.deleted().await.expect("deleted");
    assert!(deleted.iter().any(|account| account.user.id == mia.user.id));
}

#[laravel::test(app = support::app)]
async fn an_open_browser_alone_deletes_no_account_without_a_password(app: Application) {
    support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let old = cloud
        .users
        .credentials(mia.user.id)
        .await
        .expect("credentials")
        .password;
    assert!(
        cloud
            .users
            .set_password_hash(mia.user.id, &old, acloud_core::users::NO_PASSWORD)
            .await
            .expect("hash")
    );
    let account = app::support::Account::from(
        cloud
            .users
            .credentials(mia.user.id)
            .await
            .expect("credentials"),
    );

    rejected(
        &app.delete("/account")
            .acting_as(&account)
            .json(json!({"username": "mia"}))
            .await,
        "confirmation",
    );
    assert!(cloud.users.credentials(mia.user.id).await.is_ok());
    app.delete("/account")
        .acting_as(&account)
        .with_session(confirmed_now())
        .json(json!({"username": "mia"}))
        .await
        .assert_redirect();
}
