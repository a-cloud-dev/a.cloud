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

fn card(name: &str, birthday: Value) -> Value {
    json!({ "fields": { "fullName": name, "prefix": "", "givenName": "", "middleName": "", "familyName": "", "suffix": "", "nickname": "", "organization": "", "jobTitle": "", "emails": [], "phones": [], "addresses": [], "urls": [], "birthday": birthday, "notes": "", "labels": [] } })
}

async fn add(app: &Application, session: &TestResponse, book: &str, body: Value) {
    app.post(format!("/contacts/books/{book}/cards"))
        .with_cookies_from(session)
        .json(body)
        .await
        .assert_created();
}

async fn birthdays(app: &Application, session: &TestResponse, query: &str) -> TestResponse {
    app.get(format!("/contacts/birthdays?{query}"))
        .header("accept", "application/json")
        .with_cookies_from(session)
        .await
}

async fn seed(app: &Application, session: &TestResponse) {
    add(
        app,
        session,
        "contacts",
        card("Eva Berg", json!("1990-04-12")),
    )
    .await;
    app.post("/contacts/books/contacts/import")
        .with_cookies_from(session)
        .body("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:karl\r\nFN:Karl Klein\r\nN:Klein;Karl;;;\r\nBDAY:--0412\r\nEND:VCARD\r\n")
        .await
        .assert_created();
    add(app, session, "contacts", card("Ohne Datum", Value::Null)).await;
}

#[laravel::test(app = support::app)]
async fn birthdays_are_listed_by_date_with_the_age_when_the_year_is_known(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    seed(&app, &session).await;

    let mine = birthdays(&app, &session, "from=2026-04-01&to=2027-04-30").await;
    mine.assert_ok();
    let found = mine.json()["birthdays"].clone();
    assert_eq!(found.as_array().map(Vec::len), Some(4));
    assert_eq!(found[0]["name"], "Eva Berg");
    assert_eq!(found[0]["date"], "2026-04-12");
    assert_eq!(found[0]["age"], 36);
    assert_eq!(found[1]["name"], "Karl Klein");
    assert_eq!(found[1]["age"], Value::Null);
    assert_eq!(found[2]["date"], "2027-04-12");
}

#[laravel::test(app = support::app)]
async fn another_person_sees_birthdays_only_after_the_book_is_shared(app: Application) {
    support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await.user.id;
    let alice_session = sign_in(&app, "alice").await;
    let bob_session = sign_in(&app, "bob").await;
    seed(&app, &alice_session).await;

    let none = birthdays(&app, &bob_session, "from=2026-04-01&to=2027-04-30").await;
    assert_eq!(none.json()["birthdays"], json!([]));

    app.post("/contacts/books/contacts/shares")
        .with_cookies_from(&alice_session)
        .json(json!({ "grantee": { "kind": "user", "id": bob }, "role": "view" }))
        .await
        .assert_created();
    let shared = birthdays(&app, &bob_session, "from=2026-04-01&to=2026-04-30").await;
    let found = shared.json()["birthdays"].clone();
    assert_eq!(found.as_array().map(Vec::len), Some(2));
    assert_eq!(found[0]["addressBookId"], "contacts_shared_by_alice");
}

#[laravel::test(app = support::app)]
async fn birthdays_need_a_sign_in_and_a_sane_range(app: Application) {
    support::member(&app, "alice", false).await;
    app.get("/contacts/birthdays?from=2026-01-01&to=2026-02-01")
        .header("accept", "application/json")
        .await
        .assert_status(401);
    let session = sign_in(&app, "alice").await;
    birthdays(&app, &session, "from=2026-01-01&to=2030-01-01")
        .await
        .assert_status(422);
    birthdays(&app, &session, "from=bad&to=2026-01-01")
        .await
        .assert_status(422);
}

#[laravel::test(app = support::app)]
async fn a_birthday_without_a_year_is_written_and_shown_in_the_calendar_feed(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let created = app
        .post("/contacts/books/contacts/cards")
        .with_cookies_from(&session)
        .json(card("Eva Berg", json!("--0412")))
        .await;
    created.assert_created();
    let view = created.json()["changes"][0]["after"].clone();
    assert_eq!(view["birthday"], "--04-12");

    let found = birthdays(&app, &session, "from=2026-04-01&to=2026-04-30").await;
    assert_eq!(found.json()["birthdays"][0]["date"], "2026-04-12");
    assert_eq!(found.json()["birthdays"][0]["age"], Value::Null);

    let uid = view["uid"].as_str().expect("uid");
    let invalid = app
        .put(format!("/contacts/books/contacts/cards/{uid}"))
        .with_cookies_from(&session)
        .header("accept", "application/json")
        .json(json!({ "patch": { "birthday": "--1340" }, "expectedEtag": view["etag"] }))
        .await;
    invalid.assert_status(422);
}
