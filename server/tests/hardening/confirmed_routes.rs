use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

const FREE: &[(&str, &str)] = &[
    (
        "DELETE /admin/apps/{id}",
        "takes an app away and keeps its data",
    ),
    ("DELETE /admin/invitations/{id}", "ends an invitation"),
    ("POST /admin/ai/test", "asks the stored provider"),
    (
        "POST /admin/sending/test",
        "sends one fixed text through the stored server",
    ),
    (
        "DELETE /admin/sending",
        "stops all mail, password resets included",
    ),
    (
        "DELETE /admin/iam/plugin-resources/{id}/decision",
        "calls off a handover or a deletion",
    ),
    ("POST /admin/iam/check", "only asks"),
    ("POST /admin/iam/who-can", "only asks"),
    (
        "POST /admin/store/registries/{id}/sync",
        "reads a registry again",
    ),
    (
        "DELETE /admin/plugins/{id}/component-keys",
        "deletes a signing key of an app for good, which only takes away",
    ),
    (
        "DELETE /admin/plugins/{id}/component-servers",
        "closes a server",
    ),
    ("DELETE /admin/users/{id}/sessions", "signs out"),
    ("DELETE /admin/users/{id}/sessions/{session}", "signs out"),
    ("DELETE /admin/security/sessions", "signs out"),
    (
        "DELETE /admin/security/users/{id}/tokens",
        "ends app passwords for good, which only takes away",
    ),
    ("PUT /admin/users/{id}", "asks when it widens, tested below"),
    (
        "PUT /admin/users/{id}/suspension",
        "asks when it lets back in",
    ),
    ("POST /admin/groups", "makes an empty group"),
    ("POST /admin/team-folders", "makes a folder nobody is in"),
    (
        "PUT /admin/team-folders/{id}",
        "renames a folder and sets its quota",
    ),
    (
        "DELETE /admin/team-folders/{id}",
        "puts a folder in the bin, from where it comes back",
    ),
    (
        "DELETE /admin/team-folders/{id}/groups/{group}",
        "takes access",
    ),
    (
        "DELETE /admin/settings/logo",
        "removes the picture every visitor sees",
    ),
    (
        "POST /admin/settings/logo",
        "replaces the picture every visitor sees",
    ),
    ("POST /admin/search/backfill", "indexes again"),
    ("POST /admin/search/retry", "indexes again"),
    (
        "GET /admin/iam/users/{id}/access",
        "shows one person's roles on the screen",
    ),
    (
        "GET /admin/users/{id}/deletion",
        "counts what a deletion would touch",
    ),
    ("GET /store/artwork/{sha256}", "a picture of a store page"),
];

fn refused(response: &TestResponse, route: &str) {
    assert_eq!(response.status().as_u16(), 422, "{route}");
    assert_eq!(response.json()["code"], "confirmation_required", "{route}");
}

fn path_of(pattern: &str) -> String {
    let filled = |part: &str| {
        if part.starts_with('{') {
            "1".to_owned()
        } else {
            part.to_owned()
        }
    };
    pattern.split('/').map(filled).collect::<Vec<_>>().join("/")
}

#[laravel::test(app = support::app)]
async fn every_change_and_file_of_the_administration_asks_again_or_says_why_not(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mut free = FREE.to_vec();

    for route in acloud_api::ROUTES {
        let is_admin = route.path.starts_with("/admin") || route.path.starts_with("/store");
        let is_page = route.method == "GET" && route.table == "pages";
        if is_page || !is_admin {
            continue;
        }
        let name = format!("{} {}", route.method, route.path);
        if let Some(found) = free.iter().position(|(listed, _)| *listed == name) {
            free.remove(found);
            continue;
        }
        let path = path_of(route.path);
        let request = match route.method {
            "GET" => app.get(path).header("accept", "application/json"),
            "POST" => app.post(path),
            "PUT" => app.put(path),
            "PATCH" => app.patch(path),
            _ => app.delete(path),
        };
        refused(&request.json(json!({})).acting_as(&admin).await, &name);
    }

    assert_eq!(free, [], "listed as free, but there is no such route");
}

#[laravel::test(app = support::app)]
async fn another_address_or_way_back_in_asks_the_administrator_again(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let bob = support::member(&app, "bob", false).await.user.id;
    let account = format!("/admin/users/{bob}");
    let change = |email: &str, is_disabled: bool| {
        app.put(&account)
            .json(json!({"displayName": "Bob", "email": email, "isAdmin": false, "isDisabled": is_disabled}))
            .acting_as(&admin)
    };
    let suspend = |is_suspended: bool| {
        app.put(format!("{account}/suspension"))
            .json(json!({"isSuspended": is_suspended}))
            .acting_as(&admin)
    };

    refused(&change("eve@example.org", false).await, "address");
    change("eve@example.org", false)
        .with_session(support::confirmed())
        .await
        .assert_redirect();
    change("eve@example.org", false).await.assert_redirect();
    change("eve@example.org", true).await.assert_redirect();
    refused(&change("eve@example.org", false).await, "enable");
    suspend(true).await.assert_redirect();
    refused(&suspend(false).await, "suspension");
}

#[laravel::test(app = support::app)]
async fn every_way_of_deleting_an_account_asks_the_administrator_again(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let bob = support::member(&app, "bob", false).await.user.id;

    for body in [
        json!({"mode": "trash"}),
        json!({"mode": "purge"}),
        json!({"mode": "user", "targetId": admin.user.id}),
        json!({"mode": "team", "targetId": 1}),
    ] {
        let asked = app
            .delete(format!("/admin/users/{bob}"))
            .json(body.clone())
            .acting_as(&admin)
            .await;
        refused(&asked, &body.to_string());
    }

    let cloud = app.resolve::<acloud_core::Cloud>().await;
    assert_eq!(cloud.users.count().await.expect("count"), 2);
}
