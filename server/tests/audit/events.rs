use acloud_base::Ask;
use acloud_base::audit::retention_days;
use acloud_base::audit::search;
use acloud_base::audit::{Filter, Recorded};
use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_files::shares::SharedWith;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

fn fresh() -> serde_json::Value {
    serde_json::json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } })
}

pub async fn events(app: &Application, action: &str) -> Vec<Recorded> {
    let cloud = app.resolve::<Cloud>().await;
    let filter = Filter {
        action: Some(action.to_owned()),
        ..Filter::default()
    };

    search(
        &mut cloud.base.connection().await.expect("connection"),
        &filter,
        &Ask::first(50),
    )
    .await
    .expect("search")
    .items
}

#[laravel::test(app = support::app)]
async fn sign_ins_and_failures_are_recorded_with_address_time_and_actor(app: Application) {
    let account = support::member(&app, "alice", false).await;
    app.post("/login")
        .with_ip([203, 0, 113, 9])
        .header("user-agent", "Firefox")
        .form([("login", "alice"), ("password", "not the password")])
        .await
        .assert_guest();
    app.post("/login")
        .with_ip([203, 0, 113, 9])
        .header("user-agent", "Firefox")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_authenticated();

    let found = events(&app, "auth.login").await;

    assert_eq!(found.len(), 2);
    let (failure, success) = (&found[1], &found[0]);
    assert_eq!(
        (failure.outcome.as_str(), success.outcome.as_str()),
        ("fail", "ok")
    );
    assert_eq!(success.actor_id, Some(account.user.id));
    assert_eq!(success.actor_name, "alice");
    assert_eq!(success.ip, "203.0.113.9");
    assert_eq!(success.user_agent, "Firefox");
    assert!(success.at > 0);
    assert_eq!(
        success.details.0.get("method").map(String::as_str),
        Some("password")
    );
}

#[laravel::test(app = support::app)]
async fn an_unknown_login_is_recorded_without_storing_what_was_typed(app: Application) {
    app.post("/login")
        .form([
            ("login", "hunter2-typed-into-the-wrong-box"),
            ("password", "x"),
        ])
        .await
        .assert_guest();

    let found = events(&app, "auth.login").await;

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actor_name, "unknown");
    assert!(
        !serde_json::to_string(&found[0].details.0)
            .expect("json")
            .contains("hunter2")
    );
    assert!(!found[0].object_label.contains("hunter2"));
}

pub async fn make_folder(app: &Application, owner: &app::support::Account) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud
        .files()
        .root(owner.user.id)
        .await
        .expect("root")
        .node
        .id;

    cloud
        .files()
        .create_dir(owner.user.id, root, "docs")
        .await
        .expect("dir")
        .node
        .id
}

async fn act(
    app: &Application,
    admin: &app::support::Account,
    alice: &app::support::Account,
    folder: i64,
) -> String {
    app.post(format!("/files/{folder}/shares"))
        .acting_as(alice)
        .json(json!({ "grantee": { "kind": "link" }, "role": "viewer" }))
        .await
        .assert_status(201);
    let created = app
        .post("/account/apps")
        .acting_as(alice)
        .with_session(fresh())
        .json(json!({ "name": "phone" }))
        .await;
    app.post("/admin/users")
        .acting_as(admin)
        .from("/admin/users")
        .form([("username", "bob"), ("password", support::PASSWORD)])
        .await
        .assert_redirect_back();

    created.json()["secret"]
        .as_str()
        .expect("secret")
        .to_owned()
}

#[laravel::test(app = support::app)]
async fn shares_links_app_passwords_and_admin_actions_are_recorded(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let folder = make_folder(&app, &alice).await;

    let secret = act(&app, &admin, &alice, folder).await;

    let shares = events(&app, "share.create").await;
    assert_eq!(shares[0].actor_name, "alice");
    assert_eq!(shares[0].object_id, folder.to_string());
    assert_eq!(events(&app, "app_password.create").await.len(), 1);
    assert_eq!(
        events(&app, "admin.user.create").await[0].actor_name,
        "root"
    );
    assert_no_secrets(&events(&app, "").await, &secret);
}

fn assert_no_secrets(found: &[Recorded], secret: &str) {
    let dump = serde_json::to_string(
        &found
            .iter()
            .map(|e| (&e.details.0, &e.object_label, &e.actor_name))
            .collect::<Vec<_>>(),
    )
    .expect("json");
    for hidden in [secret, support::PASSWORD] {
        assert!(!dump.contains(hidden));
    }
}

#[laravel::test(app = support::app)]
async fn only_administrators_search_the_log_and_set_the_retention(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "alice", false).await;
    app.post("/account/apps")
        .with_session(fresh())
        .acting_as(&member)
        .json(json!({ "name": "phone" }))
        .await
        .assert_status(201);

    app.get("/admin/audit")
        .acting_as(&member)
        .await
        .assert_forbidden();
    let page = app
        .get("/admin/audit?action=app_password")
        .acting_as(&admin)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("admin/Audit")
        .has_count("page.events", 1)
        .equals("settings.retentionDays", 365);
    app.get("/admin/audit?action=share.")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("page.events", 0);
    app.put("/admin/audit/settings")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(json!({ "retentionDays": 30 }))
        .await
        .assert_redirect();
    let cloud = app.resolve::<Cloud>().await;
    assert_eq!(
        retention_days(&mut cloud.base.connection().await.expect("connection"))
            .await
            .expect("days"),
        30
    );
    assert_eq!(events(&app, "admin.audit_settings").await.len(), 1);
}

#[laravel::test(app = support::app)]
async fn a_refused_form_and_a_guest_led_to_the_sign_in_are_recorded_as_failed(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let form = [("name", "")];
    let page = app.post("/admin/groups").from("/admin/groups");
    let refused = page.acting_as(&admin).form(form).await;
    refused.assert_redirect_back_with_errors(&["name"]);
    app.post("/admin/groups")
        .form([("name", "guests")])
        .await
        .assert_redirect_to("/login");
    app.post("/admin/groups")
        .acting_as(&admin)
        .form([("name", "crew")])
        .await
        .assert_valid(&[]);

    let found = events(&app, "admin.group.create").await;

    let outcomes: Vec<&str> = found.iter().map(|event| event.outcome.as_str()).collect();
    assert_eq!(outcomes, ["ok", "fail", "fail"]);
}

#[laravel::test(app = support::app)]
async fn a_visitor_whom_a_rule_turns_away_at_a_link_is_recorded_as_its_visitor(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let alice = support::member(&app, "alice", false).await;
    let folder = make_folder(&app, &alice).await;
    let made = app
        .post(format!("/files/{folder}/shares"))
        .acting_as(&alice)
        .json(json!({ "grantee": { "kind": "link" }, "role": "viewer" }))
        .await;
    made.assert_status(201);
    let cloud = app.resolve::<Cloud>().await;
    let shared = cloud.shares().of_node(alice.user.id, folder).await;
    let link = shared.expect("shares").remove(0);
    let SharedWith::Link { token, .. } = link.with else {
        panic!("a link");
    };
    let rule = RuleFields {
        name: "No links".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.share.link".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    let made = cloud.iam.create_rule(&cloud.by(admin.user.id), &rule).await;
    made.expect("rule");

    app.get(format!("/s/{token}")).await.assert_not_found();
    cloud.iam.drain_refusals().await;

    let found = events(&app, "iam.decision.deny").await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actor_name, format!("visitor of link {}", link.id));
    assert_eq!(found[0].actor_id, None);
}

#[laravel::test(app = support::app)]
async fn a_group_change_refused_for_the_role_stands_once_in_the_trail(app: Application) {
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;

    app.post("/admin/groups")
        .acting_as(&bob)
        .form([("name", "crew")])
        .await
        .assert_forbidden();
    cloud.iam.drain_refusals().await;

    let changes = events(&app, "admin.group.create").await;
    let outcomes: Vec<&str> = changes.iter().map(|event| event.outcome.as_str()).collect();
    assert_eq!(outcomes, ["fail"]);
    assert_eq!(events(&app, "iam.decision.deny").await.len(), 0);
}
