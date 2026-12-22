#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const FEED: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:holiday-1@example.test\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20261224\r\nSUMMARY:Heiligabend\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:holiday-2@example.test\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:Weihnachten\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

async fn sign_in(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", login), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();
    response
}

fn event(calendar: &str) -> Value {
    json!({
        "calendarId": calendar,
        "fields": {
            "title": "Eigener Termin", "description": "", "location": "", "start": "2026-03-02T09:00:00",
            "timeZone": "Europe/Berlin", "duration": "PT1H", "showWithoutTime": false, "status": "confirmed",
            "freeBusyStatus": "busy", "privacy": "public", "color": null, "participants": {}, "links": {},
            "alerts": [], "kind": "event", "bufferBefore": 0, "bufferAfter": 0
        },
        "recurrenceRules": []
    })
}

#[laravel::test(app = support::app)]
async fn subscriptions_to_private_or_insecure_addresses_are_refused(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    for url in [
        "https://127.0.0.1/feed.ics",
        "https://10.1.2.3/feed.ics",
        "https://192.168.0.7/feed.ics",
        "https://169.254.169.254/latest/meta-data",
        "https://[::1]/feed.ics",
        "https://localhost/feed.ics",
        "https://intranet/feed.ics",
        "https://printer.local/feed.ics",
        "http://example.com/feed.ics",
        "https://user:secret@example.com/feed.ics",
        "file:///etc/passwd",
        "ftp://example.com/feed.ics",
    ] {
        app.post("/calendar/subscriptions")
            .with_cookies_from(&session)
            .json(json!({ "name": "Feiertage", "color": "#1a73e8", "url": url }))
            .await
            .assert_status(422);
    }
    let all = app
        .get("/calendar/calendars")
        .with_cookies_from(&session)
        .await;
    assert_eq!(all.json().as_array().expect("calendars").len(), 1);
}

const SECOND: &str = "BEGIN:VEVENT\r\nUID:holiday-2@example.test\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:Weihnachten\r\nEND:VEVENT\r\n";

async fn subscribed(
    app: &Application,
    user: i64,
) -> (
    acloud_core::collections::Collection,
    acloud_core::calendar::Due,
) {
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .calendars
        .subscribe(
            user,
            "Feiertage",
            "#1a73e8",
            "webcal://example.com/de.ics",
            None,
        )
        .await
        .expect("subscribe")
}

#[laravel::test(app = support::app)]
async fn a_feed_adds_updates_and_removes_events_without_churn(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let (_, due) = subscribed(&app, alice.user.id).await;
    assert_eq!(due.url, "https://example.com/de.ics");
    let counts = |done: acloud_core::calendar::Imported| (done.added, done.updated, done.removed);
    let first = cloud.calendars.apply_feed(&due, FEED).await.expect("apply");
    assert_eq!(counts(first), (2, 0, 0));
    let again = cloud.calendars.apply_feed(&due, FEED).await.expect("apply");
    assert_eq!(counts(again), (0, 0, 0));
    let cut = cloud
        .calendars
        .apply_feed(&due, &FEED.replace(SECOND, ""))
        .await
        .expect("apply");
    assert_eq!(counts(cut), (0, 0, 1));
}

#[laravel::test(app = support::app)]
async fn a_subscribed_calendar_is_read_only_for_everyone(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let session = sign_in(&app, "alice").await;
    let cloud = app.resolve::<Cloud>().await;
    let (collection, due) = subscribed(&app, alice.user.id).await;
    cloud.calendars.apply_feed(&due, FEED).await.expect("apply");
    let listed = app
        .get("/calendar/calendars")
        .with_cookies_from(&session)
        .await
        .json();
    let feed = listed
        .as_array()
        .expect("calendars")
        .iter()
        .find(|calendar| calendar["id"] == collection.uri.as_str())
        .expect("the subscription is listed")
        .clone();
    assert_eq!(feed["rights"]["mayWriteAll"], false);
    assert_eq!(feed["subscription"]["url"], "https://example.com/de.ics");
    assert!(feed["subscription"]["lastFetchedMs"].is_i64());
    app.post("/calendar/events")
        .with_cookies_from(&session)
        .json(event(&collection.uri))
        .await
        .assert_status(403);
    app.post(format!("/calendar/calendars/{}/import", collection.uri))
        .with_cookies_from(&session)
        .body(FEED)
        .await
        .assert_status(403);
    let bob = sign_in(&app, "bob").await;
    app.post(format!("/calendar/calendars/{}/refresh", collection.uri))
        .with_cookies_from(&bob)
        .await
        .assert_status(404);
}

#[laravel::test(app = support::app)]
async fn events_are_imported_and_exported_and_stay_with_their_owner(app: Application) {
    support::member(&app, "alice", false).await;
    let alice = sign_in(&app, "alice").await;
    app.post("/calendar/events")
        .with_cookies_from(&alice)
        .json(event("personal"))
        .await
        .assert_created();
    let done = app
        .post("/calendar/calendars/personal/import")
        .with_cookies_from(&alice)
        .body(FEED)
        .await;
    done.assert_ok();
    assert_eq!(done.json()["added"], 2);
    let repeat = app
        .post("/calendar/calendars/personal/import")
        .with_cookies_from(&alice)
        .body(FEED)
        .await;
    assert_eq!(repeat.json()["added"], 0);
    app.post("/calendar/calendars/personal/import")
        .with_cookies_from(&alice)
        .header("accept", "application/json")
        .body("not a calendar")
        .await
        .assert_status(422);

    let export = app
        .get("/calendar/calendars/personal/export")
        .with_cookies_from(&alice)
        .await;
    export.assert_ok();
    let text = export.text();
    assert_eq!(text.matches("BEGIN:VEVENT").count(), 3);
    assert!(text.contains("SUMMARY:Heiligabend"));
}

#[laravel::test(app = support::app)]
async fn another_person_exports_nothing_of_mine(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    app.post("/calendar/events")
        .with_cookies_from(&alice)
        .json(event("personal"))
        .await
        .assert_created();
    let own = app
        .get("/calendar/calendars/personal/export")
        .with_cookies_from(&bob)
        .await;
    assert_eq!(own.text().matches("BEGIN:VEVENT").count(), 0);
    app.get("/calendar/calendars/nobody/export")
        .with_cookies_from(&bob)
        .await
        .assert_status(404);
}

#[laravel::test(app = support::app)]
async fn settings_are_kept_per_person_and_validated(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let defaults = app
        .get("/calendar/settings")
        .with_cookies_from(&alice)
        .await;
    assert_eq!(defaults.json()["weekStart"], 1);
    assert_eq!(defaults.json()["workDays"], json!([1, 2, 3, 4, 5]));
    let wanted = settings_body();
    let saved = app
        .put("/calendar/settings")
        .with_cookies_from(&alice)
        .json(wanted.clone())
        .await;
    saved.assert_ok();
    assert_eq!(saved.json(), wanted);
    assert_eq!(
        app.get("/calendar/settings")
            .with_cookies_from(&bob)
            .await
            .json()["weekStart"],
        1
    );
    app.get("/calendar")
        .with_cookies_from(&alice)
        .await
        .assert_inertia();
}

fn settings_body() -> Value {
    json!({
        "weekStart": 7, "showWeekends": false, "showWeekNumbers": false, "workStart": 480,
        "workEnd": 960, "workDays": [1, 2, 3, 4], "secondZone": "Asia/Tokyo",
        "defaultReminder": 15, "defaultView": "month"
    })
}

#[laravel::test(app = support::app)]
async fn broken_settings_are_refused_with_a_422(app: Application) {
    support::member(&app, "alice", false).await;
    let alice = sign_in(&app, "alice").await;
    for broken in [
        json!({ "weekStart": 9 }),
        json!({ "workStart": 900, "workEnd": 600 }),
        json!({ "secondZone": "Mars/Olympus" }),
        json!({ "defaultView": "decade" }),
        json!({ "workDays": [0] }),
    ] {
        let mut body = settings_body();
        for (key, value) in broken.as_object().expect("object") {
            body[key] = value.clone();
        }
        app.put("/calendar/settings")
            .with_cookies_from(&alice)
            .json(body)
            .await
            .assert_status(422);
    }
}

#[laravel::test(app = support::app)]
async fn the_refresh_interval_is_kept_and_limited(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let (collection, _) = subscribed(&app, alice.user.id).await;
    let path = format!("/calendar/calendars/{}", collection.uri);
    let changed = app
        .put(&path)
        .with_cookies_from(&session)
        .json(json!({ "refreshSeconds": 3600 }))
        .await;
    changed.assert_ok();
    assert_eq!(changed.json()["subscription"]["refreshSeconds"], 3600);
    for seconds in [60, 10_000_000] {
        app.put(&path)
            .with_cookies_from(&session)
            .json(json!({ "refreshSeconds": seconds }))
            .await
            .assert_status(422);
    }
    app.post("/calendar/subscriptions")
        .with_cookies_from(&session)
        .json(json!({ "name": "Zu oft", "color": "#1a73e8", "url": "https://example.com/x.ics", "refreshSeconds": 30 }))
        .await
        .assert_status(422);
}
