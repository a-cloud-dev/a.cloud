#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn details(title: Value, department: Value) -> Value {
    json!({
        "displayName": "Mia", "email": null, "isAdmin": false, "isDisabled": false,
        "quotaBytes": null, "title": title, "department": department,
    })
}

async fn held(app: &Application, person: i64) -> (String, String) {
    let cloud = app.resolve::<Cloud>().await;
    let found = cloud.users.find(person).await.expect("person");
    (found.title, found.department)
}

fn pair(title: &str, department: &str) -> (String, String) {
    (title.to_owned(), department.to_owned())
}

async fn let_people_change_their_own(app: &Application, admin: &app::support::Account) {
    app.put("/admin/settings")
        .acting_as(admin)
        .with_session(crate::support::confirmed())
        .json(json!({
            "name": "a.cloud", "language": "en", "startPage": "home", "linksEnabled": true,
            "linkExpiryDays": 0, "linkPasswordRequired": false, "nextcloudClients": true,
            "ownPosition": true,
        }))
        .await
        .assert_redirect();
}

#[laravel::test(app = support::app)]
async fn an_administrator_gives_people_a_title_and_a_department(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let address = format!("/admin/users/{}", mia.user.id);
    let new = json!({
        "username": "ben", "password": support::PASSWORD, "displayName": "Ben",
        "email": null, "isAdmin": false, "quotaBytes": null, "title": "Cook", "department": "Kitchen",
    });

    app.post("/admin/users")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(new)
        .await
        .assert_redirect();
    app.put(address.as_str())
        .acting_as(&admin)
        .json(details(json!("Head of sales"), json!("Sales")))
        .await
        .assert_redirect();
    app.put(address.as_str())
        .acting_as(&admin)
        .json(details(Value::Null, Value::Null))
        .await
        .assert_redirect();

    assert_eq!(
        held(&app, mia.user.id).await,
        pair("Head of sales", "Sales")
    );
    app.get("/admin/users?department=Kitchen")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("users", 1)
        .equals("users.0.username", "ben")
        .equals("users.0.title", "Cook")
        .equals("users.0.titleFrom", Value::Null)
        .equals("departments", json!(["Kitchen", "Sales"]))
        .equals("filters.department", "Kitchen");
    let refused = app
        .put(address.as_str())
        .acting_as(&admin)
        .json(details(json!("x".repeat(101)), Value::Null))
        .await;
    refused.assert_status(422);
    assert_eq!(refused.json()["field"], "title");
}

#[laravel::test(app = support::app)]
async fn people_see_their_title_and_change_it_only_when_they_may(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let own = json!({
        "displayName": "Mia", "email": null, "timeZone": "", "title": "Queen", "department": "",
    });

    app.put("/account/profile")
        .acting_as(&mia)
        .json(own.clone())
        .await
        .assert_forbidden();
    app.get("/account")
        .acting_as(&mia)
        .await
        .assert_inertia()
        .equals("profile.canEditPosition", false);
    assert_eq!(held(&app, mia.user.id).await, pair("", ""));

    let_people_change_their_own(&app, &admin).await;
    app.put("/account/profile")
        .acting_as(&mia)
        .json(own)
        .await
        .assert_redirect();
    let mia = support::as_stored(&app, &mia).await;

    app.get("/account")
        .acting_as(&mia)
        .await
        .assert_inertia()
        .equals("profile.canEditPosition", true)
        .equals("profile.title", "Queen")
        .equals("me.title", "Queen");
}

#[laravel::test(app = support::app)]
async fn nextcloud_clients_read_the_title_as_role(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    app.put(format!("/admin/users/{}", mia.user.id))
        .acting_as(&admin)
        .json(details(json!("Cook"), json!("Kitchen")))
        .await
        .assert_redirect();

    app.get("/ocs/v2.php/cloud/user?format=json")
        .header("authorization", support::basic("mia", support::PASSWORD))
        .await
        .assert_json(json!({"ocs": {"data": {
            "role": "Cook", "organisation": "Kitchen", "headline": "",
        }}}));
}

#[laravel::test(app = support::app)]
async fn somebody_to_share_with_is_shown_with_their_title(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    app.put(format!("/admin/users/{}", mia.user.id))
        .acting_as(&admin)
        .json(details(json!("Cook"), json!("Kitchen")))
        .await
        .assert_redirect();

    app.get("/share-targets?q=mia")
        .acting_as(&admin)
        .await
        .assert_json(json!({"people": [{
            "displayName": "Mia", "title": "Cook", "department": "Kitchen",
        }]}));
}
