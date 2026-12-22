#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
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

fn person(name: &str, email: &str) -> Value {
    json!({
        "fields": {
            "fullName": name, "prefix": "", "givenName": "", "middleName": "", "familyName": "", "suffix": "",
            "nickname": "", "organization": "", "jobTitle": "",
            "emails": [{ "label": "work", "value": email }], "phones": [], "addresses": [], "urls": [],
            "birthday": null, "notes": "", "labels": ["Team"]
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
    created.json()["changes"][0]["after"].clone()
}

#[laravel::test(app = support::app)]
async fn the_page_carries_the_list_the_counts_the_card_and_the_duplicates_as_props(
    app: Application,
) {
    support::member(&app, "alice", false).await;
    let alice = sign_in(&app, "alice").await;
    let eva = create(&app, &alice, person("Eva Berg", "eva@example.org")).await;
    create(&app, &alice, person("Eva  Berg", "eva@example.org")).await;
    create(&app, &alice, person("Hugo Moser", "hugo@example.org")).await;
    let uid = eva["uid"].as_str().expect("uid").to_owned();

    let page = app
        .get("/contacts?q=hugo")
        .with_cookies_from(&alice)
        .await
        .assert_inertia();
    page.component("contacts/Contacts")
        .equals("list.total", 1)
        .equals("list.contacts.0.fullName", "Hugo Moser")
        .equals("counts.total", 3)
        .equals("counts.labels.0", json!({ "name": "Team", "count": 3 }))
        .equals("contact", Value::Null)
        .has_count("duplicates", 0);
    page.reload_only(&["counts"])
        .await
        .equals("counts.total", 3)
        .missing("list");

    app.get(format!("/contacts?book=contacts&uid={uid}"))
        .with_cookies_from(&alice)
        .await
        .assert_inertia()
        .equals("contact.fullName", "Eva Berg")
        .equals("list", Value::Null);
    app.get("/contacts?book=contacts&uid=missing")
        .with_cookies_from(&alice)
        .await
        .assert_inertia()
        .equals("contact", Value::Null);
    app.get("/contacts?mode=merge")
        .with_cookies_from(&alice)
        .await
        .assert_inertia()
        .has_count("duplicates", 1)
        .has_count("duplicates.0.members", 2)
        .equals("duplicates.0.book", "contacts");
    app.get("/contacts?label=Team&offset=2")
        .with_cookies_from(&alice)
        .await
        .assert_inertia()
        .equals("list.total", 3)
        .has_count("list.contacts", 1);
}

fn bulk_cards(from: usize, to: usize) -> String {
    (from..to)
        .map(|number| {
            format!(
                "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:bulk-{number}\r\nFN:Bulk{number:05} Zed\r\nN:Zed;Bulk{number:05};;;\r\nEMAIL:bulk{number}@example.org\r\nEND:VCARD\r\n"
            )
        })
        .collect()
}

async fn seed_bulk(app: &Application, user: i64) {
    let cloud = app.resolve::<Cloud>().await;
    for from in [0, 2000, 4000] {
        let report = cloud
            .contacts
            .import(user, "contacts", &bulk_cards(from, (from + 2000).min(5000)))
            .await
            .expect("import");
        assert!(report.failed.is_empty());
    }
}

async fn pages_of_bulk(app: &Application, alice: &TestResponse) {
    let at = async |query: &str| {
        app.get(format!("/contacts?{query}"))
            .with_cookies_from(alice)
            .await
            .assert_inertia()
    };
    at("offset=100")
        .await
        .has_count("list.contacts", 100)
        .equals("list.contacts.0.fullName", "Bulk00100 Zed");
    at("offset=4950")
        .await
        .equals("list.total", 5000)
        .has_count("list.contacts", 50)
        .equals("list.contacts.49.fullName", "Bulk04999 Zed");
    at("offset=5000").await.has_count("list.contacts", 0);
    at("q=Bulk03999")
        .await
        .equals("list.total", 1)
        .equals("list.contacts.0.fullName", "Bulk03999 Zed");
}

#[laravel::test(app = support::app)]
async fn thousands_of_contacts_stay_fast_and_the_list_prop_carries_only_one_page(app: Application) {
    let account = support::member(&app, "alice", false).await;
    seed_bulk(&app, account.user.id).await;
    let alice = sign_in(&app, "alice").await;

    let started = std::time::Instant::now();
    let page = app
        .get("/contacts")
        .with_cookies_from(&alice)
        .await
        .assert_inertia();
    let first_visit = started.elapsed();
    page.equals("list.total", 5000)
        .equals("counts.total", 5000)
        .has_count("list.contacts", 100)
        .equals("list.contacts.0.fullName", "Bulk00000 Zed")
        .equals("list.contacts.99.fullName", "Bulk00099 Zed");

    let started = std::time::Instant::now();
    let partial = page.reload_only(&["list"]).await;
    let reload = started.elapsed();
    partial
        .equals("list.total", 5000)
        .has_count("list.contacts", 100)
        .missing("counts")
        .missing("books");

    pages_of_bulk(&app, &alice).await;

    let budget = std::time::Duration::from_secs(3);
    assert!(first_visit < budget, "first visit took {first_visit:?}");
    assert!(reload < budget, "partial reload took {reload:?}");
}
