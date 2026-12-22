#![expect(clippy::expect_used)]

use crate::support;
mod books;
mod invites;
mod notices;
mod roles;

use acloud_core::Cloud;
use acloud_core::identity::AuditFilter;
use acloud_core::users::UserUpdate;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const FROM: i64 = 1_772_323_200_000;
const TO: i64 = 1_790_000_000_000;

pub async fn sign_in(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", login), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();
    response
}

pub async fn with_email(app: &Application, name: &str, email: &str) -> i64 {
    let account = support::member(app, name, false).await;
    let cloud = app.resolve::<Cloud>().await;
    let update = UserUpdate {
        display_name: name.to_owned(),
        email: Some(email.to_owned()),
        is_admin: true,
        is_disabled: false,
        quota_bytes: None,
    };
    cloud
        .users
        .update(account.user.id, &update)
        .await
        .expect("email");
    account.user.id
}

pub fn event(title: &str, guests: &[&str], privacy: &str) -> Value {
    let mut people = serde_json::Map::new();
    people.insert("alice@example.org".into(), json!({ "name": "Alice", "email": "alice@example.org", "roles": ["owner"], "participationStatus": "accepted", "kind": "individual" }));
    for guest in guests {
        people.insert((*guest).into(), json!({ "name": "", "email": guest, "roles": ["attendee"], "participationStatus": "needs-action", "kind": "individual" }));
    }
    json!({
        "calendarId": "personal",
        "fields": {
            "title": title, "description": "", "location": "", "start": "2026-06-02T09:00:00", "timeZone": "Europe/Berlin",
            "duration": "PT1H", "showWithoutTime": false, "status": "confirmed", "freeBusyStatus": "busy", "privacy": privacy,
            "color": null, "participants": if guests.is_empty() { json!({}) } else { Value::Object(people) }, "links": {}, "alerts": [],
            "kind": "event", "bufferBefore": 0, "bufferAfter": 0
        },
        "recurrenceRules": []
    })
}

pub async fn create(app: &Application, session: &TestResponse, body: Value) -> Value {
    let created = app
        .post("/calendar/events")
        .with_cookies_from(session)
        .json(body)
        .await;
    created.assert_created();
    created.json()
}
