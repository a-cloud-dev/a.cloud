use crate::support;
use acloud_core::Cloud;
use acloud_core::identity::AuditFilter;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const FROM: i64 = 1_772_323_200_000;
const TO: i64 = 1_790_000_000_000;

async fn sign_in(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", login), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();
    response
}

fn weekly(title: &str) -> Value {
    json!({
        "calendarId": "personal",
        "fields": {
            "title": title, "description": "Raum 5", "location": "M\u{fc}nchen", "start": "2026-03-02T09:00:00",
            "timeZone": "Europe/Berlin", "duration": "PT1H", "showWithoutTime": false, "status": "confirmed",
            "freeBusyStatus": "busy", "privacy": "public", "color": null, "participants": {}, "links": {},
            "alerts": [{ "minutesBefore": 10 }], "kind": "event", "bufferBefore": 0, "bufferAfter": 0
        },
        "recurrenceRules": [{ "frequency": "weekly", "byDay": [{ "day": "mo" }], "count": 10 }]
    })
}

async fn create(app: &Application, session: &TestResponse, title: &str) -> Value {
    let created = app
        .post("/calendar/events")
        .with_cookies_from(session)
        .json(weekly(title))
        .await;
    created.assert_created();
    assert!(
        created.json()["changeId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    );
    created.json()["changes"][0]["after"].clone()
}

#[laravel::test(app = support::app)]
async fn the_page_needs_a_real_sign_in_and_lists_the_calendars(app: Application) {
    support::member(&app, "alice", false).await;
    app.get("/calendar").await.assert_redirect_to("/login");
    let session = sign_in(&app, "alice").await;
    app.get("/calendar")
        .with_cookies_from(&session)
        .await
        .assert_ok()
        .assert_inertia()
        .component("calendar/Calendar")
        .equals("calendars.0.id", "personal")
        .equals("calendars.0.rights.mayAdmin", true)
        .equals("calendars.0.isDefault", true);
}

#[laravel::test(app = support::app)]
async fn events_are_created_listed_changed_and_removed_with_their_scope(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let event = create(&app, &session, "Montag").await;
    let (uid, id) = (
        event["uid"].as_str().expect("uid").to_owned(),
        event["id"].as_str().expect("id").to_owned(),
    );
    assert_eq!(id, format!("personal/{uid}"));
    assert_eq!(event["sequence"], 0);

    let listed = app
        .get(format!("/calendar/events?from={FROM}&to={TO}"))
        .with_cookies_from(&session)
        .await;
    listed.assert_ok();
    assert_eq!(
        listed.json()["occurrences"]
            .as_array()
            .expect("occurrences")
            .len(),
        10
    );
    assert_eq!(listed.json()["events"][0]["fields"], Value::Null);
    assert_eq!(listed.json()["events"][0]["title"], "Montag");

    let path = format!("/calendar/calendars/personal/events/{uid}");
    let moved = app
        .put(&path)
        .with_cookies_from(&session)
        .json(json!({ "scope": "this", "recurrenceId": "2026-03-16T09:00:00", "patch": { "start": "2026-03-16T14:00:00", "description": "" }, "expectedSequence": 0 }))
        .await;
    moved.assert_ok();
    let after = &moved.json()["changes"][0]["after"];
    assert_eq!(after["sequence"], 1);
    assert_eq!(
        after["recurrenceOverrides"]["2026-03-16T09:00:00"]["start"],
        "2026-03-16T14:00:00"
    );
    assert_eq!(
        after["recurrenceOverrides"]["2026-03-16T09:00:00"]["description"], "",
        "an empty text is a real value, not a missing one"
    );

    let stale = app
        .put(&path)
        .with_cookies_from(&session)
        .json(
            json!({ "scope": "all", "patch": { "title": "Zu sp\u{e4}t" }, "expectedSequence": 0 }),
        )
        .await;
    stale
        .assert_status(409)
        .assert_json(json!({ "code": "stale_event" }));
}

#[laravel::test(app = support::app)]
async fn a_series_is_split_and_its_pieces_are_deleted_with_their_scope(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let event = create(&app, &session, "Montag").await;
    let uid = event["uid"].as_str().expect("uid").to_owned();
    let path = format!("/calendar/calendars/personal/events/{uid}");
    let split = app
        .put(&path)
        .with_cookies_from(&session)
        .json(json!({ "scope": "following", "recurrenceId": "2026-04-06T09:00:00", "patch": { "title": "Neu" }, "expectedSequence": 0 }))
        .await;
    split.assert_ok();
    assert_eq!(
        split.json()["changes"].as_array().expect("changes").len(),
        2
    );
    let tail_uid = split.json()["changes"][1]["after"]["uid"]
        .as_str()
        .expect("tail")
        .to_owned();

    let deleted = app
        .delete(format!(
            "{path}?scope=this&recurrenceId=2026-03-09T09:00:00&expectedSequence=1"
        ))
        .with_cookies_from(&session)
        .await;
    deleted.assert_ok();
    assert_eq!(
        deleted.json()["changes"][0]["after"]["recurrenceOverrides"]["2026-03-09T09:00:00"]["excluded"],
        true
    );

    let gone = app
        .delete(format!("/calendar/calendars/personal/events/{tail_uid}"))
        .with_cookies_from(&session)
        .await;
    gone.assert_ok();
    assert_eq!(gone.json()["changes"][0]["after"], Value::Null);
    app.get(format!(
        "/calendar/events?from={FROM}&to={TO}&calendars=personal"
    ))
    .with_cookies_from(&session)
    .await
    .assert_ok();
}

#[laravel::test(app = support::app)]
async fn limits_validation_and_foreign_access_have_stable_errors(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let event = create(&app, &alice, "Privat").await;
    let uid = event["uid"].as_str().expect("uid");

    app.get("/calendar/events?from=0&to=99999999999999")
        .with_cookies_from(&alice)
        .header("accept", "application/json")
        .await
        .assert_status(422)
        .assert_json(json!({ "code": "invalid", "field": "range" }));
    app.get(format!("/calendar/events?from={FROM}"))
        .with_cookies_from(&alice)
        .header("accept", "application/json")
        .await
        .assert_status(422)
        .assert_json(json!({ "field": "range" }));
    app.post("/calendar/events")
        .with_cookies_from(&alice)
        .json(json!({ "calendarId": "personal", "fields": { "title": 5 } }))
        .await
        .assert_status(422)
        .assert_json(json!({ "field": "body" }));
    let mut bad = weekly("x");
    bad["fields"]["start"] = json!("morgen");
    app.post("/calendar/events")
        .with_cookies_from(&alice)
        .json(bad)
        .await
        .assert_status(422)
        .assert_json(json!({ "code": "invalid" }));
    app.put(format!("/calendar/calendars/personal/events/{uid}"))
        .with_cookies_from(&bob)
        .json(json!({ "scope": "all", "patch": { "title": "gekapert" }, "expectedSequence": 0 }))
        .await
        .assert_status(404)
        .assert_json(json!({ "code": "not_found" }));
    app.delete(format!("/calendar/calendars/personal/events/{uid}"))
        .with_cookies_from(&bob)
        .await
        .assert_status(404);
    let seen = app
        .get(format!("/calendar/events?from={FROM}&to={TO}"))
        .with_cookies_from(&bob)
        .await;
    assert_eq!(seen.json()["events"].as_array().expect("events").len(), 0);
}

#[laravel::test(app = support::app)]
async fn changes_need_the_csrf_token_or_the_same_origin_and_a_login(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    app.post("/calendar/events")
        .with_cookies_from(&session)
        .header("sec-fetch-site", "cross-site")
        .json(weekly("Fremd"))
        .await
        .assert_status(403)
        .assert_json(json!({ "code": "csrf" }));
    app.post("/calendar/events")
        .header("accept", "application/json")
        .json(weekly("Gast"))
        .await
        .assert_status(401)
        .assert_json(json!({ "code": "unauthorized" }));
    app.get(format!("/calendar/events?from={FROM}&to={TO}"))
        .header("accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test(app = support::app)]
async fn calendars_are_managed_and_deleting_one_is_audited(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let created = app
        .post("/calendar/calendars")
        .with_cookies_from(&session)
        .json(json!({ "name": "Arbeit", "color": "#d93025", "timeZone": "Europe/Berlin" }))
        .await;
    created.assert_created();
    let id = created.json()["id"].as_str().expect("id").to_owned();
    assert_eq!(created.json()["rights"]["mayDelete"], true);
    let renamed = app
        .put(format!("/calendar/calendars/{id}"))
        .with_cookies_from(&session)
        .json(json!({ "name": "Arbeit 2" }))
        .await;
    renamed.assert_ok();
    assert_eq!(renamed.json()["name"], "Arbeit 2");
    let all = app
        .get("/calendar/calendars")
        .with_cookies_from(&session)
        .await;
    assert_eq!(all.json().as_array().expect("calendars").len(), 2);
    app.delete("/calendar/calendars/personal")
        .with_cookies_from(&session)
        .await
        .assert_status(403);
    app.delete(format!("/calendar/calendars/{id}"))
        .with_cookies_from(&session)
        .await
        .assert_status(204);
    let cloud = app.resolve::<Cloud>().await;
    let filter = AuditFilter {
        action: Some("calendar.delete".to_owned()),
        ..AuditFilter::default()
    };
    let found = cloud
        .identity
        .audit
        .search(&filter, 10)
        .await
        .expect("audit");
    let found: Vec<_> = found
        .into_iter()
        .filter(|event| event.object_label == id)
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (
            found[0].actor_name.as_str(),
            found[0].actor_id,
            found[0].object_label.as_str()
        ),
        ("alice", Some(alice.user.id), id.as_str())
    );
}

#[laravel::test(app = support::app)]
async fn bad_calendar_input_is_refused_with_the_field_named(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    app.post("/calendar/calendars")
        .with_cookies_from(&session)
        .json(json!({ "name": "Kaputt", "color": "red", "timeZone": null }))
        .await
        .assert_status(422)
        .assert_json(json!({ "field": "color" }));
    app.post("/calendar/calendars")
        .with_cookies_from(&session)
        .json(json!({ "name": "Zone", "color": "#fff", "timeZone": "Mars/Base" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = support::app)]
async fn an_event_from_another_client_survives_an_edit_from_the_web(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let ical = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Mozilla.org//Thunderbird//EN\r\nBEGIN:VEVENT\r\nUID:tb-1\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nSUMMARY:Aus Thunderbird\r\nX-MOZ-GENERATION:3\r\nATTENDEE;CN=Eva;PARTSTAT=ACCEPTED:mailto:eva@example.org\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:x\r\nTRIGGER:-PT30M\r\nX-MOZ-LASTACK:20260309T000000Z\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .collections
        .put(
            alice.user.id,
            acloud_core::collections::Kind::Calendar,
            "personal",
            "tb-1.ics",
            ical,
            acloud_core::files::Condition::None,
        )
        .await
        .expect("a client stored the event");
    let session = sign_in(&app, "alice").await;
    let seen = app
        .get(format!("/calendar/events?from={FROM}&to={TO}"))
        .with_cookies_from(&session)
        .await;
    assert_eq!(seen.json()["events"][0]["uid"], "tb-1");
    assert_eq!(seen.json()["events"][0]["alerts"][0]["minutesBefore"], 30);
    app.put("/calendar/calendars/personal/events/tb-1")
        .with_cookies_from(&session)
        .json(json!({ "scope": "all", "patch": { "title": "Aus dem Web" }, "expectedSequence": 0 }))
        .await
        .assert_ok();
    let back = cloud
        .collections
        .object(
            alice.user.id,
            acloud_core::collections::Kind::Calendar,
            "personal",
            "tb-1.ics",
        )
        .await
        .expect("read back");
    let text = back.data;
    assert!(text.contains("SUMMARY:Aus dem Web"));
    for kept in [
        "X-MOZ-GENERATION:3",
        "ATTENDEE;CN=Eva;PARTSTAT=ACCEPTED:mailto:eva@example.org",
        "X-MOZ-LASTACK:20260309T000000Z",
        "TRIGGER:-PT30M",
        "PRODID:-//Mozilla.org//Thunderbird//EN",
    ] {
        assert!(text.contains(kept), "{kept} survived: {text}");
    }
}
