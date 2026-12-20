#![expect(dead_code, clippy::expect_used)]

mod support;

use app::support::Account;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn config(app: &Application, who: &Account) -> Value {
    app.get("/projects/WFL/config").acting_as(who).await.json()
}

async fn change(app: &Application, who: &Account, body: Value) -> TestResponse {
    app.post("/projects/WFL/config")
        .acting_as(who)
        .from("/projects")
        .json(body)
        .await
}

fn status(config: &Value, name: &str) -> i64 {
    config["statuses"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["name"] == name))
        .and_then(|s| s["id"].as_i64())
        .expect("status")
}

async fn new_issue(app: &Application, who: &Account) -> i64 {
    let config = config(app, who).await;
    let task = config["types"]
        .as_array()
        .and_then(|all| all.iter().find(|t| t["name"] == "Task"))
        .and_then(|t| t["id"].as_i64())
        .expect("task");
    let made = app
        .post("/projects/WFL/issues")
        .acting_as(who)
        .from("/projects")
        .json(json!({"typeId": task, "summary": "Walk the workflow", "labels": [], "componentIds": [], "versionIds": []}))
        .await;
    made.assert_created();
    made.json()["id"].as_i64().expect("id")
}

async fn workflow_project(app: &Application, alice: &Account, bob: &Account) -> Value {
    app.post("/projects")
        .acting_as(alice)
        .from("/projects")
        .json(json!({"key": "WFL", "name": "Workflow", "kind": "kanban"}))
        .await
        .assert_created();
    app.put("/projects/WFL/members")
        .acting_as(alice)
        .from("/projects")
        .json(json!({"userId": bob.user.id, "role": "member"}))
        .await
        .assert_ok();
    config(app, alice).await
}

#[laravel::test(app = support::suite_app)]
async fn only_administrators_rename_statuses_and_change_their_category(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let before = workflow_project(&app, &alice, &bob).await;
    let review = status(&before, "In Review");

    change(
        &app,
        &bob,
        json!({"action": "renameStatus", "id": review, "name": "QA", "category": "progress"}),
    )
    .await
    .assert_forbidden();
    change(
        &app,
        &alice,
        json!({"action": "renameStatus", "id": review, "name": "QA", "category": "todo"}),
    )
    .await
    .assert_ok();
    let after = config(&app, &alice).await;
    assert_eq!(status(&after, "QA"), review);
    let renamed = after["statuses"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["id"] == review))
        .expect("status");
    assert_eq!(renamed["category"], "todo");
}

#[laravel::test(app = support::suite_app)]
async fn the_matrix_of_allowed_moves_decides_which_transitions_work(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let before = workflow_project(&app, &alice, &bob).await;
    let (todo, done) = (status(&before, "To Do"), status(&before, "Done"));

    let to_done: Vec<i64> = before["transitions"]
        .as_array()
        .expect("transitions")
        .iter()
        .filter(|t| t["toStatusId"] == done)
        .filter_map(|t| t["id"].as_i64())
        .collect();
    for id in to_done {
        change(
            &app,
            &alice,
            json!({"action": "removeTransition", "id": id}),
        )
        .await
        .assert_ok();
    }
    let issue = new_issue(&app, &alice).await;
    let go = |status: i64| {
        app.post(format!("/projects/issue/{issue}/move"))
            .acting_as(&alice)
            .from("/projects")
            .json(json!({"statusId": status}))
    };
    go(done).await.assert_unprocessable();

    change(&app, &alice, json!({"action": "addTransition", "name": "Finish", "fromStatusId": todo, "toStatusId": done})).await.assert_ok();
    go(done).await.assert_ok();
    app.get("/projects/WFL/issues/WFL-1")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("issue.issue.resolved", true);
}
