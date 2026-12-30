use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

const FREE: &[(&str, &str)] = &[
    ("DELETE /admin/apps/{id}", "takes an app away"),
    ("DELETE /admin/apps/{id}/data", "deletes what is left"),
    ("PUT /admin/apps/{id}/opens", "chooses among installed apps"),
    ("DELETE /admin/invitations/{id}", "ends an invitation"),
    ("POST /admin/ai/test", "asks the stored provider"),
    ("POST /admin/sending/test", "sends with what is stored"),
    ("DELETE /admin/sending", "stops sending"),
    (
        "PUT /admin/audit/settings",
        "says how long the trail is kept",
    ),
    ("POST /admin/iam/check", "only asks"),
    ("POST /admin/iam/who-can", "only asks"),
    (
        "POST /admin/store/registries/{id}/sync",
        "reads a registry again",
    ),
    ("DELETE /admin/plugins/{id}/component-keys", "deletes keys"),
    (
        "DELETE /admin/plugins/{id}/component-servers",
        "closes a server",
    ),
    ("DELETE /admin/users/{id}/sessions", "signs out"),
    ("DELETE /admin/users/{id}/sessions/{session}", "signs out"),
    ("DELETE /admin/security/sessions", "signs out"),
    (
        "DELETE /admin/security/users/{id}/tokens",
        "ends app passwords",
    ),
    ("DELETE /admin/users/{id}", "removes an account"),
    ("DELETE /admin/users/{id}/purge", "removes an account"),
    ("PUT /admin/users/{id}", "asks when it widens, tested below"),
    (
        "PUT /admin/users/{id}/suspension",
        "asks when it lets back in",
    ),
    ("POST /admin/groups", "makes an empty group"),
    ("POST /admin/team-folders", "makes a folder nobody is in"),
    ("PUT /admin/team-folders/{id}", "names and limits a folder"),
    (
        "DELETE /admin/team-folders/{id}",
        "puts a folder in the bin",
    ),
    ("DELETE /admin/team-folders/{id}/purge", "deletes a folder"),
    (
        "DELETE /admin/team-folders/{id}/groups/{group}",
        "takes access",
    ),
    ("DELETE /admin/settings/logo", "a picture"),
    ("POST /admin/settings/logo", "a picture"),
    ("POST /admin/search/backfill", "indexes again"),
    ("POST /admin/search/retry", "indexes again"),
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
async fn every_change_of_the_administration_asks_again_or_says_why_not(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mut free = FREE.to_vec();

    for route in acloud_api::ROUTES {
        let is_admin = route.path.starts_with("/admin") || route.path.starts_with("/store");
        if route.method == "GET" || !is_admin {
            continue;
        }
        let name = format!("{} {}", route.method, route.path);
        if let Some(found) = free.iter().position(|(listed, _)| *listed == name) {
            free.remove(found);
            continue;
        }
        let path = path_of(route.path);
        let request = match route.method {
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
