#![expect(dead_code, clippy::expect_used)]

mod support;

use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn project_with_issue(
    app: &Application,
    who: &app::support::Account,
    key: &str,
    summary: &str,
) -> Value {
    app.post("/projects")
        .acting_as(who)
        .from("/projects")
        .json(json!({"key": key, "name": format!("Project {key}"), "kind": "kanban"}))
        .await
        .assert_created();
    let config = app
        .get(format!("/projects/{key}/config"))
        .acting_as(who)
        .await;
    let task = config.json()["types"]
        .as_array()
        .and_then(|types| types.iter().find(|t| t["name"] == "Task"))
        .and_then(|t| t["id"].as_i64())
        .expect("task type");
    let created = app
        .post(format!("/projects/{key}/issues"))
        .acting_as(who)
        .from("/projects")
        .json(json!({"typeId": task, "summary": summary, "labels": [], "componentIds": [], "versionIds": []}))
        .await;
    created.assert_created();
    created.json()
}

#[laravel::test(app = support::suite_app)]
async fn today_lists_the_open_issues_assigned_to_the_user(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let issue = project_with_issue(&app, &alice, "TODAY", "Water the plants").await;
    let id = issue["id"].as_i64().expect("id");
    app.patch(format!("/projects/issue/{id}"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"assigneeId": alice.user.id}))
        .await
        .assert_ok();

    app.get("/home")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("home.issues.0.key", "TODAY-1")
        .equals("home.issues.0.summary", "Water the plants");
}

#[laravel::test(app = support::suite_app)]
async fn a_whole_group_joins_a_project_and_its_members_gain_access(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let group = cloud.groups.create("builders").await.expect("group");
    cloud
        .groups
        .set_members(group.id, &[mia.user.id])
        .await
        .expect("members");
    project_with_issue(&app, &alice, "TEAM", "Pour the foundation").await;

    app.get("/projects/TEAM/board")
        .acting_as(&mia)
        .await
        .assert_not_found();
    let found = app
        .get("/projects/TEAM/candidates?q=build")
        .acting_as(&alice)
        .await;
    found.assert_ok();
    assert_eq!(found.json()["groups"][0]["name"], "builders");
    app.put("/projects/TEAM/members")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"groupId": group.id, "role": "member"}))
        .await
        .assert_ok();

    app.get("/projects/TEAM/board")
        .acting_as(&mia)
        .await
        .assert_ok();
    let after = app
        .get("/projects/TEAM/candidates?q=build")
        .acting_as(&alice)
        .await;
    assert_eq!(after.json()["groups"], json!([]));
    app.get("/projects/TEAM/candidates?q=build")
        .acting_as(&mia)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::suite_app)]
async fn issues_import_from_csv_and_export_without_formula_injection(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    project_with_issue(&app, &alice, "CSV", "Existing issue").await;
    let file = "Summary,Type,Priority,Labels,Points,Due\n\
                Plan the launch,Story,high,\"alpha beta\",3,2027-01-15\n\
                =HYPERLINK(\"http://evil\"),Task,,,,\n\
                ,Task,,,,\n\
                Broken type,Dragon,,,,\n";

    let imported = app
        .post("/projects/CSV/import")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"csv": file}))
        .await;
    imported.assert_ok();
    assert_eq!(imported.json()["created"], 2);
    assert_eq!(imported.json()["failed"].as_array().map(Vec::len), Some(2));
    app.post("/projects/CSV/import")
        .acting_as(&bob)
        .from("/projects")
        .json(json!({"csv": file}))
        .await
        .assert_not_found();

    let exported = app
        .get("/projects/export?q=project%20%3D%20CSV")
        .acting_as(&alice)
        .await;
    exported.assert_ok();
    let text = exported.text();
    assert!(text.starts_with("Key,Type,Summary,Status,Priority,Assignee,Labels,Points,Due"));
    assert!(text.contains("Plan the launch"));
    assert!(text.contains("'=HYPERLINK"));
    assert!(!text.contains(",=HYPERLINK"));
}

#[laravel::test(app = support::suite_app)]
async fn rules_act_on_created_and_moved_issues_and_only_administrators_manage_them(
    app: Application,
) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    project_with_issue(&app, &alice, "AUTO", "First issue").await;
    app.put("/projects/AUTO/members")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"userId": bob.user.id, "role": "member"}))
        .await
        .assert_ok();
    let config = app
        .get("/projects/AUTO/config")
        .acting_as(&alice)
        .await
        .json();
    let done = config["statuses"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["category"] == "done"))
        .and_then(|s| s["id"].as_i64())
        .expect("done status");

    add_rules(&app, &alice, done).await;
    app.post("/projects/AUTO/rules")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"name": "Bad", "event": "created", "action": "priority", "argument": "9"}))
        .await
        .assert_unprocessable();
    app.get("/projects/AUTO/rules")
        .acting_as(&bob)
        .await
        .assert_forbidden();

    let created = issue_in(&app, &bob, "AUTO", "Fix the roof").await;
    let id = created["id"].as_i64().expect("id");
    let detail = app
        .get(format!(
            "/projects/AUTO/issues/{}",
            created["key"].as_str().expect("key")
        ))
        .acting_as(&bob)
        .await;
    detail
        .assert_inertia()
        .equals("issue.issue.labels.0", "triage")
        .equals("issue.issue.priority", 5);

    app.post(format!("/projects/issue/{id}/move"))
        .acting_as(&bob)
        .from("/projects")
        .json(json!({"statusId": done}))
        .await
        .assert_ok();
    app.get(format!(
        "/projects/AUTO/issues/{}",
        created["key"].as_str().expect("key")
    ))
    .acting_as(&bob)
    .await
    .assert_inertia()
    .equals("issue.comments.0.bodyText", "Shipped, thank you");
}

async fn add_rules(app: &Application, who: &app::support::Account, done: i64) {
    for rule in [
        json!({"name": "Triage", "event": "created", "action": "label", "argument": "triage"}),
        json!({"name": "Urgent", "event": "created", "action": "priority", "argument": "5"}),
        json!({"name": "Thanks", "event": "moved", "toStatusId": done, "action": "comment", "argument": "Shipped, thank you"}),
    ] {
        app.post("/projects/AUTO/rules")
            .acting_as(who)
            .from("/projects")
            .json(rule)
            .await
            .assert_created();
    }
}

async fn issue_in(
    app: &Application,
    who: &app::support::Account,
    key: &str,
    summary: &str,
) -> Value {
    let config = app
        .get(format!("/projects/{key}/config"))
        .acting_as(who)
        .await
        .json();
    let task = config["types"]
        .as_array()
        .and_then(|all| all.iter().find(|t| t["name"] == "Task"))
        .and_then(|t| t["id"].as_i64())
        .expect("task");
    let created = app
        .post(format!("/projects/{key}/issues"))
        .acting_as(who)
        .from("/projects")
        .json(json!({"typeId": task, "summary": summary, "labels": [], "componentIds": [], "versionIds": []}))
        .await;
    created.assert_created();
    created.json()
}

#[laravel::test(app = support::suite_app)]
async fn a_dashboard_shows_gadgets_over_the_issues_the_user_can_see(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    project_with_issue(&app, &alice, "DASH", "Count me").await;
    issue_in(&app, &alice, "DASH", "Count me too").await;

    let mut first = 0;
    for gadget in [
        json!({"title": "All issues", "kind": "list", "query": ""}),
        json!({"title": "By status", "kind": "count", "query": "project = DASH", "groupBy": "status"}),
    ] {
        let made = app
            .post("/projects/dashboard/gadgets")
            .acting_as(&alice)
            .from("/projects")
            .json(gadget)
            .await;
        made.assert_created();
        first = if first == 0 {
            made.json()["id"].as_i64().expect("id")
        } else {
            first
        };
    }
    app.post("/projects/dashboard/gadgets")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"title": "Broken", "kind": "list", "query": "status ="}))
        .await
        .assert_unprocessable();

    let page = app.get("/projects/dashboard").acting_as(&alice).await;
    page.assert_inertia()
        .component("projects/Dashboard")
        .equals("gadgets.0.total", 2)
        .equals("gadgets.0.issues.0.key", "DASH-2")
        .equals("gadgets.1.buckets.0.count", 2);
    let theirs = app.get("/projects/dashboard").acting_as(&bob).await;
    theirs.assert_inertia().missing("gadgets.0");
    let id = first;
    app.delete(format!("/projects/dashboard/gadgets/{id}"))
        .acting_as(&bob)
        .from("/projects")
        .await
        .assert_not_found();
    app.delete(format!("/projects/dashboard/gadgets/{id}"))
        .acting_as(&alice)
        .from("/projects")
        .await
        .assert_no_content();
}

#[laravel::test(app = support::suite_app)]
async fn a_saved_filter_is_renamed_shared_and_unshared_only_by_its_owner(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let made = app
        .post("/projects/filter")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"name": "Mine", "query": "priority = High"}))
        .await;
    made.assert_created();
    let id = made.json()["id"].as_i64().expect("id");

    app.put(format!("/projects/filter/{id}"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"name": "Urgent", "query": "priority = High"}))
        .await
        .assert_ok();
    app.get("/projects")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .missing("filters.0");
    app.put(format!("/projects/filter/{id}"))
        .acting_as(&bob)
        .from("/projects")
        .json(json!({"name": "Stolen", "query": "priority = High"}))
        .await
        .assert_not_found();
    app.post(format!("/projects/filter/{id}/shares"))
        .acting_as(&bob)
        .from("/projects")
        .json(json!({"userId": bob.user.id}))
        .await
        .assert_not_found();

    let shared = app
        .post(format!("/projects/filter/{id}/shares"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"userId": bob.user.id}))
        .await;
    shared.assert_ok();
    let share = shared.json()[0]["id"].as_i64().expect("share");
    app.get("/projects")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .equals("filters.0.name", "Urgent");
    app.delete(format!("/projects/filter/{id}/shares/{share}"))
        .acting_as(&alice)
        .from("/projects")
        .await
        .assert_ok();
    app.get("/projects")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .missing("filters.0");
}
