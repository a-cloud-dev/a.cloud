use crate::support;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn sign_in(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", login), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();
    response
}

async fn create(app: &Application, session: &TestResponse) -> Value {
    let created = app
        .post("/calendar/events")
        .with_cookies_from(session)
        .json(json!({
            "calendarId": "personal",
            "fields": {
                "title": "Serie", "description": "", "location": "", "start": "2026-03-02T09:00:00",
                "timeZone": "Europe/Berlin", "duration": "PT1H", "showWithoutTime": false, "status": "confirmed",
                "freeBusyStatus": "busy", "privacy": "public", "color": null, "participants": {}, "links": {},
                "alerts": [], "kind": "event", "bufferBefore": 0, "bufferAfter": 0
            },
            "recurrenceRules": [{ "frequency": "weekly", "byDay": [{ "day": "mo" }], "count": 10 }]
        }))
        .await;
    created.assert_created();
    created.json()["changes"][0]["after"].clone()
}

#[laravel::test(app = support::app)]
async fn a_change_can_be_undone_only_by_its_author_and_only_while_nothing_else_changed(
    app: Application,
) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let event = create(&app, &alice).await;
    let uid = event["uid"].as_str().expect("uid").to_owned();
    let path = format!("/calendar/calendars/personal/events/{uid}");
    let cut = app
        .delete(format!(
            "{path}?scope=following&recurrenceId=2026-03-16T09:00:00"
        ))
        .with_cookies_from(&alice)
        .await;
    cut.assert_ok();
    let change = cut.json()["changeId"]
        .as_str()
        .expect("change id")
        .to_owned();
    let undo = format!("/calendar/changes/{change}/undo");
    app.post(&undo)
        .with_cookies_from(&bob)
        .header("accept", "application/json")
        .await
        .assert_status(404)
        .assert_json(json!({ "code": "not_found" }));
    let restored = app.post(&undo).with_cookies_from(&alice).await;
    restored.assert_ok();
    assert_eq!(
        restored.json()["changes"][0]["after"]["recurrenceRules"][0]["count"],
        10
    );
    let redo = restored.json()["changeId"]
        .as_str()
        .expect("redo id")
        .to_owned();
    app.post(&undo)
        .with_cookies_from(&alice)
        .await
        .assert_status(404);
    app.put(&path)
        .with_cookies_from(&alice)
        .json(json!({ "scope": "all", "patch": { "title": "Danach geaendert" }, "expectedSequence": 0 }))
        .await
        .assert_ok();
    app.post(format!("/calendar/changes/{redo}/undo"))
        .with_cookies_from(&alice)
        .header("accept", "application/json")
        .await
        .assert_status(409)
        .assert_json(json!({ "code": "stale_event" }));
    app.post(format!("/calendar/changes/{redo}/undo"))
        .with_cookies_from(&alice)
        .header("sec-fetch-site", "cross-site")
        .header("accept", "application/json")
        .await
        .assert_status(403)
        .assert_json(json!({ "code": "csrf" }));
}
