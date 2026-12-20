#![expect(dead_code, clippy::expect_used)]

mod support;

use app::support::Account;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn configure(app: &Application, who: &Account, body: Value) -> TestResponse {
    app.post("/projects/REL/config")
        .acting_as(who)
        .from("/projects")
        .json(body)
        .await
}

async fn issue(app: &Application, who: &Account, summary: &str) -> i64 {
    let config = app.get("/projects/REL/config").acting_as(who).await.json();
    let task = config["types"]
        .as_array()
        .and_then(|all| all.iter().find(|t| t["name"] == "Task"))
        .and_then(|t| t["id"].as_i64())
        .expect("task");
    let created = app
        .post("/projects/REL/issues")
        .acting_as(who)
        .from("/projects")
        .json(json!({"typeId": task, "summary": summary, "labels": [], "componentIds": [], "versionIds": []}))
        .await;
    created.assert_created();
    created.json()["id"].as_i64().expect("id")
}

async fn version_with_two_issues(app: &Application, who: &Account) -> i64 {
    app.post("/projects")
        .acting_as(who)
        .from("/projects")
        .json(json!({"key": "REL", "name": "Releases", "kind": "kanban"}))
        .await
        .assert_created();
    configure(app, who, json!({"action": "addVersion", "name": "1.0"}))
        .await
        .assert_ok();
    let config = app.get("/projects/REL/config").acting_as(who).await.json();
    let version = config["versions"][0]["id"].as_i64().expect("version");
    let done = config["statuses"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["category"] == "done"))
        .and_then(|s| s["id"].as_i64())
        .expect("done");
    for (summary, finished) in [("Ship the signup", true), ("Ship the logout", false)] {
        let id = issue(app, who, summary).await;
        app.patch(format!("/projects/issue/{id}"))
            .acting_as(who)
            .from("/projects")
            .json(json!({"versionIds": [version]}))
            .await
            .assert_ok();
        if finished {
            app.post(format!("/projects/issue/{id}/move"))
                .acting_as(who)
                .from("/projects")
                .json(json!({"statusId": done}))
                .await
                .assert_ok();
        }
    }
    version
}

#[laravel::test(app = support::suite_app)]
async fn releases_track_progress_dates_and_archiving_and_stay_inside_the_project(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let version = version_with_two_issues(&app, &alice).await;
    let update = |name: &str, start: Value| json!({"action": "updateVersion", "id": version, "name": name, "startDate": start, "releaseDate": "2027-02-01", "description": "First public release"});

    configure(&app, &alice, update("1.0 Aurora", json!("2027-01-01")))
        .await
        .assert_ok();
    configure(&app, &alice, update("1.0", json!("soon")))
        .await
        .assert_unprocessable();
    app.get("/projects/REL/releases")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("projects/Releases")
        .equals("releases.0.name", "1.0 Aurora")
        .equals("releases.0.total", 2)
        .equals("releases.0.done", 1)
        .equals("releases.0.releaseDate", "2027-02-01");

    configure(
        &app,
        &alice,
        json!({"action": "archiveVersion", "id": version, "archived": true}),
    )
    .await
    .assert_ok();
    app.get("/projects/REL/releases")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("releases.0.archived", true);
    app.get("/projects/REL/releases")
        .acting_as(&bob)
        .await
        .assert_not_found();
}

async fn create(
    app: &Application,
    who: &Account,
    type_id: i64,
    summary: &str,
    parent: Option<i64>,
) -> i64 {
    let body = json!({"typeId": type_id, "summary": summary, "parentId": parent, "labels": [], "componentIds": [], "versionIds": []});
    let made = app
        .post("/projects/REL/issues")
        .acting_as(who)
        .from("/projects")
        .json(body)
        .await;
    made.assert_created();
    made.json()["id"].as_i64().expect("id")
}

#[laravel::test(app = support::suite_app)]
async fn the_roadmap_counts_finished_children_per_epic(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    app.post("/projects")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"key": "REL", "name": "Roadmap", "kind": "kanban"}))
        .await
        .assert_created();
    let config = app
        .get("/projects/REL/config")
        .acting_as(&alice)
        .await
        .json();
    let type_id = |name: &str| {
        config["types"]
            .as_array()
            .and_then(|all| all.iter().find(|t| t["name"] == name))
            .and_then(|t| t["id"].as_i64())
            .expect("type")
    };
    let done = config["statuses"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["category"] == "done"))
        .and_then(|s| s["id"].as_i64())
        .expect("done");
    let epic = create(&app, &alice, type_id("Epic"), "Big goal", None).await;
    let first = create(&app, &alice, type_id("Task"), "Step one", Some(epic)).await;
    create(&app, &alice, type_id("Task"), "Step two", Some(epic)).await;
    app.post(format!("/projects/issue/{first}/move"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"statusId": done}))
        .await
        .assert_ok();

    app.get("/projects/REL/roadmap")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("projects/Roadmap")
        .equals("progress.0.epicId", epic)
        .equals("progress.0.total", 2)
        .equals("progress.0.done", 1);
    app.get("/projects/REL/roadmap")
        .acting_as(&bob)
        .await
        .assert_not_found();
}
