use crate::support;
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn the_start_page_has_every_part_and_none_for_other_people(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let root = cloud.files.root(alice.user.id).await.expect("root");
    cloud
        .files
        .create_dir(alice.user.id, root.node.id, "Work")
        .await
        .expect("folder");

    app.get("/home?tz=Europe/Berlin")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("home/Home")
        .has("home.events")
        .has("home.waiting")
        .equals("home.startPage", "home")
        .missing("home.notes.0");
}

#[laravel::test(app = support::app)]
async fn administrators_get_the_backup_note_and_members_do_not(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "alice", false).await;

    app.get("/home")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("home.notes.0.kind", "backup_old")
        .equals("home.notes.0.details.days", "never");
    app.get("/home")
        .acting_as(&member)
        .await
        .assert_inertia()
        .missing("home.notes.0");
}

#[laravel::test(app = support::app)]
async fn the_front_door_follows_the_personal_start_page(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/")
        .acting_as(&alice)
        .await
        .assert_redirect_to("/home");
    app.put("/account/start-page")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"page": "files"}))
        .await
        .assert_redirect_back();
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let alice = app::support::Account::from(
        cloud
            .users
            .credentials(alice.user.id)
            .await
            .expect("reload"),
    );
    app.get("/")
        .acting_as(&alice)
        .await
        .assert_redirect_to("/files");
    app.put("/account/start-page")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"page": "mail"}))
        .await
        .assert_unprocessable();
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn the_theme_is_saved_for_the_signed_in_person_only(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;

    app.put("/account/theme")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"theme": "dark"}))
        .await
        .assert_redirect_back();
    app.put("/account/theme")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"theme": "neon"}))
        .await
        .assert_unprocessable();
    assert_eq!(
        cloud.home.theme(alice.user.id).await.expect("alice"),
        "dark"
    );
    assert_eq!(cloud.home.theme(bob.user.id).await.expect("bob"), "system");
}

#[laravel::test(app = support::app)]
async fn a_person_can_only_mark_their_own_notifications_read(app: Application) {
    use acloud_core::notifications::NewNotification;

    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let note = |title| NewNotification {
        app: "files",
        kind: "note",
        title,
        details: Default::default(),
        href: Some("/files"),
    };
    let first = cloud
        .notifications
        .push(alice.user.id, note("for alice"))
        .await
        .expect("push");

    app.post("/notifications/read")
        .acting_as(&bob)
        .from("/home")
        .json(json!({"id": format!("suite-{first}")}))
        .await
        .assert_redirect_back();
    assert_eq!(
        cloud
            .notifications
            .unread(alice.user.id)
            .await
            .expect("unread"),
        1
    );

    app.post("/notifications/read")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"id": format!("suite-{first}")}))
        .await
        .assert_redirect_back();
    assert_eq!(
        cloud
            .notifications
            .unread(alice.user.id)
            .await
            .expect("unread"),
        0
    );

    app.post("/notifications/read")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"id": "bogus"}))
        .await
        .assert_unprocessable();
}

#[laravel::test(app = support::app)]
async fn notification_preferences_are_listed_and_saved_for_the_signed_in_person(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;

    app.get("/account/notifications")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("account/Notifications")
        .equals("apps.0.app", "files")
        .equals("apps.0.enabled", true);
    app.put("/account/notifications")
        .acting_as(&alice)
        .from("/account/notifications")
        .json(json!({"app": "files", "enabled": false}))
        .await
        .assert_redirect_back();
    app.put("/account/notifications")
        .acting_as(&alice)
        .from("/account/notifications")
        .json(json!({"app": "nonsense", "enabled": false}))
        .await
        .assert_unprocessable();

    let enabled = |user| {
        let cloud = cloud.clone();
        async move { cloud.notifications.enabled_apps(user).await.expect("apps") }
    };
    assert!(!enabled(alice.user.id).await[0].1);
    assert!(enabled(bob.user.id).await[0].1);
}

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

fn end_of_local_day(now: i64, offset_hours: i64) -> i64 {
    let offset = offset_hours * HOUR;
    ((now + offset).div_euclid(DAY) + 1) * DAY - offset
}

fn event_at(start: i64) -> String {
    let stamp = |seconds: i64| {
        let days = seconds.div_euclid(DAY);
        let rest = seconds.rem_euclid(DAY);
        let (year, month, day) = civil(days);
        format!(
            "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
            rest / HOUR,
            rest % HOUR / 60,
            rest % 60
        )
    };
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:zone-1\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Zone check\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        stamp(start),
        stamp(start + HOUR / 2)
    )
}

fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[laravel::test(app = support::app)]
async fn today_follows_the_stored_time_zone_before_the_browsers(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;
    let (east, west) = ("Etc/GMT-14", "Etc/GMT+12");
    let (east_end, west_end) = (end_of_local_day(now, 14), end_of_local_day(now, -12));
    let (late, early) = if east_end > west_end {
        (east, west)
    } else {
        (west, east)
    };
    let start = east_end.max(west_end) - HOUR;
    cloud
        .collections
        .put(
            alice.user.id,
            acloud_core::collections::Kind::Calendar,
            "personal",
            "zone-1.ics",
            &event_at(start),
            acloud_core::files::Condition::None,
        )
        .await
        .expect("event");

    cloud
        .profiles
        .set_time_zone(alice.user.id, late)
        .await
        .expect("zone");
    app.get(format!("/home?tz={}", early.replace('+', "%2B")))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("home.events.day", "today")
        .equals("home.events.items.0.title", "Zone check");

    cloud
        .profiles
        .set_time_zone(alice.user.id, early)
        .await
        .expect("zone");
    app.get(format!("/home?tz={}", late.replace('+', "%2B")))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("home.events.day", "tomorrow");

    cloud
        .profiles
        .set_time_zone(alice.user.id, "")
        .await
        .expect("zone");
    app.get(format!("/home?tz={}", late.replace('+', "%2B")))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("home.events.day", "today");
}

#[laravel::test(app = support::app)]
async fn companion_returns_todays_events_and_open_issues_for_the_signed_in_user(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let raw = app
        .get("/companion")
        .acting_as(&alice)
        .await
        .assert_ok()
        .json();
    let body: acloud_api::CompanionView = serde_json::from_value(raw).expect("companion json");
    assert!(body.issues.is_empty());
}
