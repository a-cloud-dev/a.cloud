#![expect(dead_code, clippy::expect_used)]

mod support;

use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn issue(app: &Application, who: &Account, summary: &str, sprint: i64) -> i64 {
    let config = app.get("/projects/SPR/config").acting_as(who).await.json();
    let task = config["types"]
        .as_array()
        .and_then(|all| all.iter().find(|t| t["name"] == "Task"))
        .and_then(|t| t["id"].as_i64())
        .expect("task");
    let made = app
        .post("/projects/SPR/issues")
        .acting_as(who)
        .from("/projects")
        .json(json!({"typeId": task, "summary": summary, "sprintId": (sprint != 0).then_some(sprint), "labels": [], "componentIds": [], "versionIds": []}))
        .await;
    made.assert_created();
    made.json()["id"].as_i64().expect("id")
}

async fn running_sprint(app: &Application, who: &Account) -> (i64, Value) {
    app.post("/projects")
        .acting_as(who)
        .from("/projects")
        .json(json!({"key": "SPR", "name": "Sprints", "kind": "scrum"}))
        .await
        .assert_created();
    let sprint = app
        .post("/projects/SPR/sprints")
        .acting_as(who)
        .from("/projects")
        .json(json!({}))
        .await;
    sprint.assert_created();
    let sprint = sprint.json()["id"].as_i64().expect("sprint");
    let done = issue(app, who, "Finished work", sprint).await;
    issue(app, who, "Open work", sprint).await;
    app.post(format!("/projects/sprint/{sprint}/start"))
        .acting_as(who)
        .from("/projects")
        .json(json!({"name": "Sprint 1", "goal": "", "startsAt": 1_790_000_000, "endsAt": 1_791_000_000}))
        .await
        .assert_ok();
    let config = app.get("/projects/SPR/config").acting_as(who).await.json();
    let finished = config["statuses"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["category"] == "done"))
        .and_then(|s| s["id"].as_i64())
        .expect("done");
    app.post(format!("/projects/issue/{done}/move"))
        .acting_as(who)
        .from("/projects")
        .json(json!({"statusId": finished}))
        .await
        .assert_ok();
    (sprint, config)
}

#[laravel::test(app = support::suite_app)]
async fn the_sprint_report_counts_done_and_open_issues_and_completion_moves_the_rest(
    app: Application,
) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let (sprint, _) = running_sprint(&app, &alice).await;

    app.get("/projects/SPR/reports")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("projects/Reports")
        .equals("report.sprint.name", "Sprint 1")
        .equals("report.sprintDone", 1)
        .equals("report.sprintOpen", 1);
    app.get("/projects/SPR/reports")
        .acting_as(&bob)
        .await
        .assert_not_found();

    app.post(format!("/projects/sprint/{sprint}/complete"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({}))
        .await
        .assert_ok();
    app.get("/projects/SPR/backlog")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("backlog.issues.0.sprintId", Value::Null);
}

#[laravel::test(app = support::suite_app)]
async fn bulk_edit_assigns_labels_and_moves_sprints_only_where_the_user_may_edit(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let (sprint, _) = running_sprint(&app, &alice).await;
    let backlog = issue(&app, &alice, "Backlog work", 0).await;
    let bulk = |who: &Account, body: Value| {
        let request = app
            .post("/projects/issue/bulk")
            .acting_as(who)
            .from("/projects")
            .json(body);
        async move { request.await }
    };

    let done = bulk(&alice, json!({"ids": [backlog], "addLabel": "triage", "patch": {"assigneeId": alice.user.id}, "sprintId": sprint})).await;
    done.assert_ok();
    assert_eq!(done.json()["changed"], 1);
    let detail = app
        .get("/projects/SPR/issues/SPR-3")
        .acting_as(&alice)
        .await;
    detail
        .assert_inertia()
        .equals("issue.issue.labels.0", "triage")
        .equals("issue.issue.sprintId", sprint)
        .equals("issue.issue.assigneeId", alice.user.id);

    let refused = bulk(&bob, json!({"ids": [backlog], "addLabel": "hacked"})).await;
    refused.assert_ok();
    assert_eq!(refused.json()["failed"], 1);
}

#[laravel::test(app = support::suite_app)]
async fn logged_work_adds_up_lowers_the_remaining_estimate_and_is_deleted_by_its_author(
    app: Application,
) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let (_, _) = running_sprint(&app, &alice).await;
    let id = issue(&app, &alice, "Timed work", 0).await;
    app.patch(format!("/projects/issue/{id}"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"originalEstimate": 240, "remainingEstimate": 240}))
        .await
        .assert_ok();

    let log = |who: &Account, body: Value| {
        app.post(format!("/projects/issue/{id}/worklogs"))
            .acting_as(who)
            .from("/projects")
            .json(body)
    };
    log(
        &alice,
        json!({"minutes": 90, "workedOn": "2026-12-01", "note": "Pairing"}),
    )
    .await
    .assert_created();
    log(&alice, json!({"minutes": 60})).await.assert_created();
    log(&alice, json!({"minutes": 0}))
        .await
        .assert_unprocessable();
    log(&alice, json!({"minutes": 30, "workedOn": "yesterday"}))
        .await
        .assert_unprocessable();
    log(&bob, json!({"minutes": 30})).await.assert_not_found();

    let detail = app
        .get("/projects/SPR/issues/SPR-3")
        .acting_as(&alice)
        .await;
    detail
        .assert_inertia()
        .equals("issue.timeSpent", 150)
        .equals("issue.remainingEstimate", 90)
        .equals("issue.worklogs.1.note", "Pairing");
    let page = app
        .get("/projects/SPR/issues/SPR-3")
        .acting_as(&alice)
        .await;
    let first = page
        .assert_inertia()
        .prop("issue.worklogs.0.id")
        .and_then(Value::as_i64)
        .expect("id");
    app.delete(format!("/projects/worklog/{first}"))
        .acting_as(&bob)
        .from("/projects")
        .await
        .assert_not_found();
    app.delete(format!("/projects/worklog/{first}"))
        .acting_as(&alice)
        .from("/projects")
        .await
        .assert_no_content();
}

#[laravel::test(app = support::suite_app)]
async fn work_logged_without_an_estimate_leaves_the_remaining_estimate_empty(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    running_sprint(&app, &alice).await;
    let plain = issue(&app, &alice, "No estimate", 0).await;
    app.post(format!("/projects/issue/{plain}/worklogs"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"minutes": 30}))
        .await
        .assert_created();
    app.get("/projects/SPR/issues/SPR-3")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("issue.timeSpent", 30)
        .equals("issue.remainingEstimate", Value::Null);
}
