use crate::support;
use acloud_core::Cloud;
use acloud_core::iam::Ladder;
use acloud_core::testing::plugin_fill;
use app::support::Account;
use laravel::http::Method;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test(app = support::app)]
async fn only_administrators_reach_the_iam_dashboard_data(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;

    app.get("/admin/permissions")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.get("/admin/permissions")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Permissions")
        .has_count("catalogue.apps", Ladder::ALL.len())
        .has_count("rules", 0)
        .has("resources.0.label")
        .has("people.0.username")
        .has("groups");
}

fn sharing_off() -> Value {
    json!({
        "name": "External sharing off",
        "description": "",
        "effect": "deny",
        "actions": ["files.share.link"],
        "principal": null,
        "scope": null,
        "condition": "always",
        "conditionRole": null,
        "enabled": true
    })
}

async fn write_rule(
    app: &Application,
    admin: &Account,
    method: Method,
    path: &str,
    rule: &Value,
) -> TestResponse {
    app.request(method, path)
        .acting_as(admin)
        .with_session(crate::support::confirmed())
        .from("/admin/permissions")
        .json(rule)
        .header("accept", support::VISIT)
        .await
}

#[laravel::test(app = support::app)]
async fn rules_are_created_checked_explained_and_deleted_over_http(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    write_rule(
        &app,
        &admin,
        Method::POST,
        "/admin/iam/rules",
        &sharing_off(),
    )
    .await
    .assert_redirect_back_without_errors();

    let check = json!({
        "userId": member.user.id,
        "action": "files.share.link",
        "resource": {"kind": "system", "id": 0}
    });
    app.post("/admin/iam/check")
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(check.clone())
        .await
        .assert_forbidden();
    app.post("/admin/iam/check")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(check)
        .await
        .assert_ok()
        .assert_json(json!({"decision": {"allowed": false, "hidden": false}}));
    app.get(format!("/admin/iam/users/{}/access", member.user.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({"holdings": [{"role": "user", "denied": ["files.share.link"]}]}));

    let rules = cloud
        .iam
        .list_rules(&cloud.by(admin.user.id))
        .await
        .expect("rules");
    let made = rules.iter().find(|r| r.builtin.is_none()).expect("made");
    assert_eq!(made.name, "External sharing off");
    let path = format!("/admin/iam/rules/{}", made.id);
    app.delete(&path)
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .await
        .assert_forbidden();
    app.delete(&path)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/iam")
        .await
        .assert_redirect_back();
}

#[laravel::test(app = support::app)]
async fn a_rule_is_changed_over_http_and_a_refused_change_says_why(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let mut rule = sharing_off();
    write_rule(&app, &admin, Method::POST, "/admin/iam/rules", &rule)
        .await
        .assert_redirect_back_without_errors();
    let rules = cloud
        .iam
        .list_rules(&cloud.by(admin.user.id))
        .await
        .expect("rules");
    let made = rules.iter().find(|r| r.builtin.is_none()).expect("made");
    let path = format!("/admin/iam/rules/{}", made.id);

    rule["enabled"] = json!(false);
    write_rule(&app, &admin, Method::PUT, &path, &rule)
        .await
        .assert_redirect_back_without_errors();
    rule["actions"] = json!([]);
    write_rule(&app, &admin, Method::PUT, &path, &rule)
        .await
        .assert_redirect_back_with_errors(&["actions"]);

    let rules = cloud
        .iam
        .list_rules(&cloud.by(admin.user.id))
        .await
        .expect("rules");
    let changed = rules.iter().find(|r| r.id == made.id).expect("changed");
    assert!(!changed.enabled);
    assert_eq!(changed.actions, ["files.share.link"]);
}

#[laravel::test(app = support::app)]
async fn federated_and_link_shares_over_ocs_follow_the_rules(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &alice).await;
    let authorization = support::basic("alice", &secret);
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Docs")
        .await
        .expect("folder");
    let share = |kind: &'static str| {
        app.post("/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json")
            .header("authorization", &authorization)
            .form([("path", "/Docs"), ("shareType", kind), ("shareWith", "x@y")])
    };
    share("6").await.assert_not_found();
    for (name, action, kind, expected) in [
        ("Federation off", "files.share.federated", "6", 403),
        ("External sharing off", "files.share.link", "3", 403),
    ] {
        app.post("/admin/iam/rules")
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .json(json!({
                "name": name, "description": null, "effect": "deny",
                "actions": [action], "principal": null, "scope": null,
                "condition": "always", "conditionRole": null, "enabled": true
            }))
            .await
            .assert_redirect();
        let refused = share(kind).await;
        assert_eq!(refused.status().as_u16(), expected, "{name}");
    }
}

#[laravel::test(app = support::app)]
async fn only_an_administrator_names_a_manager_and_never_of_a_managed_resource(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let number = plugin_fill::add_managed_resource(&cloud.db, "notes", "kept", member.user.id)
        .await
        .expect("resource");
    let route = format!("/admin/iam/plugin-resources/{number}/manager");
    let manager = json!({"kind": "user", "id": admin.user.id});

    app.put(&route)
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(manager.clone())
        .await
        .assert_forbidden();
    app.put(&route)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(manager.clone())
        .await
        .assert_status(422);
    app.put(format!(
        "/admin/iam/plugin-resources/{}/manager",
        number + 1000
    ))
    .acting_as(&admin)
    .with_session(crate::support::confirmed())
    .json(manager)
    .await
    .assert_not_found();
}
