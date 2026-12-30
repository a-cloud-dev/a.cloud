#![expect(clippy::expect_used)]

use crate::support;

use acloud_core::Cloud;
use acloud_core::testing::plugin_fill::installed_stub;
use acloud_rights::{Call as Invocation, Principal, identity};
use app::support::Account;
use laravel::testing::prelude::*;

fn rejected(response: &laravel::testing::TestResponse, field: &str) {
    response.assert_status(422);
    assert_eq!(response.json()["field"], field);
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
