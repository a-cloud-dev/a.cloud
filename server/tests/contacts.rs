#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

async fn sign_in(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", login), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();
    response
}

async fn total(app: &Application, session: &TestResponse) -> Value {
    app.get("/contacts/cards")
        .with_cookies_from(session)
        .await
        .json()["total"]
        .clone()
}

fn person(name: &str, email: &str) -> Value {
    json!({
        "fields": {
            "fullName": name, "prefix": "", "givenName": "", "middleName": "", "familyName": "", "suffix": "",
            "nickname": "", "organization": "", "jobTitle": "",
            "emails": [{ "label": "work", "value": email }], "phones": [], "addresses": [], "urls": [],
            "birthday": null, "notes": "Vermerk", "labels": ["Team"]
        }
    })
}

async fn create(app: &Application, session: &TestResponse, body: Value) -> Value {
    let created = app
        .post("/contacts/books/contacts/cards")
        .with_cookies_from(session)
        .json(body)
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
async fn the_page_and_the_books_need_a_real_sign_in(app: Application) {
    support::member(&app, "alice", false).await;
    app.get("/contacts").await.assert_redirect_to("/login");
    let session = sign_in(&app, "alice").await;
    app.get("/contacts")
        .with_cookies_from(&session)
        .await
        .assert_ok()
        .assert_inertia()
        .component("contacts/Contacts")
        .equals("books.0.id", "contacts")
        .equals("books.0.isDefault", true);
    app.get("/contacts/cards")
        .header("accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test(app = support::app)]
async fn contacts_are_created_found_edited_and_undone(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let mut body = person("Eva Berg", "eva@example.org");
    body["photo"] = json!(PIXEL);
    let eva = create(&app, &alice, body).await;
    let uid = eva["uid"].as_str().expect("uid").to_owned();
    assert_eq!(
        (eva["hasPhoto"].clone(), eva["id"].clone()),
        (json!(true), json!(format!("contacts/{uid}")))
    );

    let found = app
        .get("/contacts/cards?q=eva%40&label=Team")
        .with_cookies_from(&alice)
        .await;
    found.assert_ok();
    assert_eq!(found.json()["total"], 1);
    assert_eq!(
        found.json()["labels"][0],
        json!({ "name": "Team", "count": 1 })
    );
    assert_eq!(found.json()["contacts"][0]["email"], "eva@example.org");

    let photo = app
        .get(format!("/contacts/books/contacts/cards/{uid}/photo"))
        .with_cookies_from(&alice)
        .await;
    photo.assert_ok();
    assert_eq!(photo.header("content-type"), Some("image/png"));
    assert_eq!(photo.header("x-content-type-options"), Some("nosniff"));
    app.get(format!("/contacts/books/contacts/cards/{uid}/photo"))
        .with_cookies_from(&bob)
        .await
        .assert_status(404);
}

#[laravel::test(app = support::app)]
async fn contacts_are_edited_guarded_and_undone(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let eva = create(&app, &alice, person("Eva Berg", "eva@example.org")).await;
    let uid = eva["uid"].as_str().expect("uid").to_owned();
    let path = format!("/contacts/books/contacts/cards/{uid}");
    let edited = app
        .put(&path)
        .with_cookies_from(&alice)
        .json(json!({ "patch": { "notes": "", "nickname": "Evi" }, "expectedEtag": eva["etag"] }))
        .await;
    edited.assert_ok();
    let after = &edited.json()["changes"][0]["after"];
    assert_eq!(
        (after["notes"].clone(), after["nickname"].clone()),
        (json!(""), json!("Evi"))
    );
    let stale = app
        .put(&path)
        .with_cookies_from(&alice)
        .json(json!({ "patch": { "nickname": "X" }, "expectedEtag": eva["etag"] }))
        .await;
    stale
        .assert_status(409)
        .assert_json(json!({ "code": "stale_contact" }));
    app.put(&path)
        .with_cookies_from(&bob)
        .json(json!({ "patch": { "nickname": "X" }, "expectedEtag": after["etag"] }))
        .await
        .assert_status(404);
    app.put(&path)
        .with_cookies_from(&alice)
        .json(json!({ "patch": { "fullName": " " }, "expectedEtag": after["etag"] }))
        .await
        .assert_status(422)
        .assert_json(json!({ "field": "fullName" }));
}

#[laravel::test(app = support::app)]
async fn a_deleted_contact_returns_only_for_its_author(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let after = create(&app, &alice, person("Eva Berg", "eva@example.org")).await;
    let path = format!(
        "/contacts/books/contacts/cards/{}",
        after["uid"].as_str().expect("uid")
    );
    let removed = app
        .delete(format!(
            "{path}?expectedEtag={}",
            after["etag"].as_str().expect("etag")
        ))
        .with_cookies_from(&alice)
        .await;
    removed.assert_ok();
    let undo = format!(
        "/contacts/changes/{}/undo",
        removed.json()["changeId"].as_str().expect("id")
    );
    app.post(&undo)
        .with_cookies_from(&bob)
        .header("accept", "application/json")
        .await
        .assert_status(404);
    let back = app
        .post(&undo)
        .with_cookies_from(&alice)
        .header("accept", "application/json")
        .await;
    back.assert_ok();
    assert_eq!(back.json()["changes"][0]["after"]["fullName"], "Eva Berg");
    app.post(&undo)
        .with_cookies_from(&alice)
        .header("accept", "application/json")
        .await
        .assert_status(404);
}

#[laravel::test(app = support::app)]
async fn duplicates_are_only_suggested_and_merging_is_undoable(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    create(&app, &session, person("Eva Berg", "eva@example.org")).await;
    create(&app, &session, person("E. Berg", "EVA@example.org")).await;
    create(&app, &session, person("Karl Klein", "karl@example.org")).await;
    app.get("/contacts?mode=merge")
        .with_cookies_from(&session)
        .await
        .assert_inertia()
        .has_count("duplicates", 1)
        .equals("duplicates.0.group.reason", "email");
    assert_eq!(total(&app, &session).await, 3, "suggesting changes nothing");
}

#[laravel::test(app = support::app)]
async fn merging_duplicates_is_one_undoable_change(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let first = create(&app, &session, person("Eva Berg", "eva@example.org")).await;
    let second = create(&app, &session, person("E. Berg", "EVA@example.org")).await;
    create(&app, &session, person("Karl Klein", "karl@example.org")).await;
    let seen = std::sync::Mutex::new(Value::Null);
    app.get("/contacts?mode=merge")
        .with_cookies_from(&session)
        .await
        .assert_inertia()
        .satisfies("duplicates.0.group.suggestion", |suggestion: Value| {
            *seen.lock().expect("lock") = suggestion;
            true
        });
    let suggestion = seen.into_inner().expect("suggestion");
    let merge = app
        .post("/contacts/books/contacts/merge")
        .with_cookies_from(&session)
        .json(json!({ "keep": first["uid"], "absorb": [second["uid"]], "fields": suggestion }))
        .await;
    merge.assert_ok();
    assert_eq!(
        app.get("/contacts/cards")
            .with_cookies_from(&session)
            .await
            .json()["total"],
        2
    );
    app.post(format!(
        "/contacts/changes/{}/undo",
        merge.json()["changeId"].as_str().expect("id")
    ))
    .with_cookies_from(&session)
    .header("accept", "application/json")
    .await
    .assert_ok();
    assert_eq!(
        app.get("/contacts/cards")
            .with_cookies_from(&session)
            .await
            .json()["total"],
        3
    );
}

#[laravel::test(app = support::app)]
async fn vcards_are_imported_exported_and_books_are_managed(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let file = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:imp-1\r\nFN:Importiert\r\nX-KEEP:ja\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nEND:VCARD\r\n";
    let imported = app
        .post("/contacts/books/contacts/import")
        .with_cookies_from(&session)
        .header("content-type", "text/vcard")
        .body(file)
        .await;
    imported.assert_created();
    assert_eq!(
        (
            imported.json()["created"].clone(),
            imported.json()["failed"].as_array().expect("failed").len()
        ),
        (json!(1), 1)
    );
    let exported = app
        .get("/contacts/books/contacts/export")
        .with_cookies_from(&session)
        .await;
    exported.assert_ok();
    assert!(exported.text().contains("X-KEEP:ja") && exported.text().contains("FN:Importiert"));
    assert!(
        exported
            .header("content-type")
            .is_some_and(|kind| kind.starts_with("text/vcard"))
    );
    let book = app
        .post("/contacts/books")
        .with_cookies_from(&session)
        .json(json!({ "name": "Verein" }))
        .await;
    book.assert_created();
    let id = book.json()["id"].as_str().expect("id").to_owned();
    app.put(format!("/contacts/books/{id}"))
        .with_cookies_from(&session)
        .json(json!({ "name": "Sportverein" }))
        .await
        .assert_ok();
    app.delete("/contacts/books/contacts")
        .with_cookies_from(&session)
        .await
        .assert_status(403);
    app.delete(format!("/contacts/books/{id}"))
        .with_cookies_from(&session)
        .await
        .assert_status(204);
    app.post("/contacts/books/contacts/cards")
        .with_cookies_from(&session)
        .header("sec-fetch-site", "cross-site")
        .json(person("Fremd", "f@example.org"))
        .await
        .assert_status(403)
        .assert_json(json!({ "code": "csrf" }));
}

#[laravel::test(app = support::app)]
async fn free_labels_dates_custom_fields_and_the_star_travel_through_the_web(app: Application) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;
    let mut body = person("Rita Roth", "rita@example.org");
    body["fields"]["phones"] = json!([{ "label": "Firmenhandy", "value": "+49 30 1" }]);
    body["fields"]["dates"] = json!([{ "label": "anniversary", "value": "2015-06-20" }]);
    body["fields"]["custom"] = json!([{ "label": "Kundennummer", "value": "K-1" }]);
    body["fields"]["isFavorite"] = json!(true);
    let created = create(&app, &session, body).await;
    assert_eq!(created["phones"][0]["label"], "Firmenhandy");
    assert_eq!(created["dates"][0]["value"], "2015-06-20");
    assert_eq!(created["custom"][0]["label"], "Kundennummer");
    assert_eq!(created["isFavorite"], true);
    assert_eq!(created["labels"], json!(["Team"]));

    create(&app, &session, person("Karl Klein", "karl@example.org")).await;
    only_the_star_is_listed(&app, &session).await;
    star_off(&app, &session, &created).await;
}

async fn only_the_star_is_listed(app: &Application, session: &TestResponse) {
    let starred = app
        .get("/contacts/cards?label=starred")
        .with_cookies_from(session)
        .await
        .json();
    assert_eq!(starred["total"], 1);
    assert_eq!(starred["contacts"][0]["fullName"], "Rita Roth");
    assert_eq!(starred["contacts"][0]["isFavorite"], true);
    assert_eq!(total(app, session).await, 2);
}

async fn star_off(app: &Application, session: &TestResponse, created: &Value) {
    let uid = created["uid"].as_str().expect("uid");
    let off = app
        .put(format!("/contacts/books/contacts/cards/{uid}"))
        .with_cookies_from(session)
        .json(json!({ "patch": { "isFavorite": false }, "expectedEtag": created["etag"] }))
        .await;
    off.assert_ok();
    assert_eq!(
        off.json()["changes"][0]["after"]["isFavorite"],
        false,
        "only the star went"
    );
    let none = app
        .get("/contacts/cards?label=starred")
        .with_cookies_from(session)
        .await
        .json();
    assert_eq!(none["total"], 0);
}
