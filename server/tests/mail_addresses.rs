#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;
use serde_json::json;

async fn world(
    app: &Application,
) -> (
    Cloud,
    app::support::Account,
    app::support::Account,
    app::support::Account,
    i64,
) {
    let admin = support::member(app, "root", true).await;
    let alice = support::member(app, "alice", false).await;
    let bob = support::member(app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let domain = cloud.mail.add_domain("here.example").await.expect("domain");
    ((*cloud).clone(), admin, alice, bob, domain.id)
}

fn address(domain: i64, name: &str, user: i64, kind: &str) -> serde_json::Value {
    json!({ "domainId": domain, "localPart": name, "userId": user, "kind": kind })
}

#[laravel::test(app = support::app)]
async fn only_administrators_manage_addresses(app: Application) {
    let (_cloud, admin, alice, _bob, domain) = world(&app).await;
    let body = address(domain, "alice", alice.user.id, "primary");
    app.post("/admin/mail/addresses")
        .acting_as(&alice)
        .json(body.clone())
        .await
        .assert_forbidden();
    app.get("/admin/mail/addresses")
        .acting_as(&alice)
        .await
        .assert_forbidden();
    let created = app
        .post("/admin/mail/addresses")
        .acting_as(&admin)
        .json(body.clone())
        .await;
    created.assert_status(201);
    assert_eq!(created.json()["address"], "alice@here.example");
    let again = app
        .post("/admin/mail/addresses")
        .acting_as(&admin)
        .header("Accept", "application/json")
        .json(body)
        .await;
    again.assert_status(422);
    let id = created.json()["id"].as_i64().expect("id");
    app.delete(format!("/admin/mail/addresses/{id}"))
        .acting_as(&alice)
        .await
        .assert_forbidden();
    app.delete(format!("/admin/mail/addresses/{id}"))
        .acting_as(&admin)
        .await
        .assert_no_content();
}

#[laravel::test(app = support::app)]
async fn each_person_sees_only_their_own_addresses_in_the_account_profile(app: Application) {
    let (_cloud, admin, alice, bob, domain) = world(&app).await;
    for (name, kind) in [("alice", "primary"), ("a.k", "alias")] {
        let body = address(domain, name, alice.user.id, kind);
        app.post("/admin/mail/addresses")
            .acting_as(&admin)
            .json(body)
            .await
            .assert_status(201);
    }
    let own = app.get("/account").acting_as(&alice).await;
    own.assert_inertia()
        .component("account/Profile")
        .has_count("addresses", 2);
    app.get("/account")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .has_count("addresses", 0);
    let page = app
        .get(format!("/admin/mail?user={}", alice.user.id))
        .acting_as(&admin)
        .await;
    page.assert_inertia()
        .component("admin/Mail")
        .has_count("addresses", 2)
        .equals("focus", alice.user.id);
    let listed = app
        .get(format!("/admin/mail/addresses?user={}", bob.user.id))
        .acting_as(&admin)
        .await;
    assert_eq!(listed.json().as_array().expect("array").len(), 0);
}
