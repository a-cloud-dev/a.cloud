#![expect(dead_code, clippy::expect_used)]

mod support;

use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn doc(text: &str) -> Value {
    json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

async fn project(app: &Application, who: &Account, key: &str, kind: &str) -> Value {
    let response = app
        .post("/projects")
        .acting_as(who)
        .from("/projects")
        .json(json!({"key": key, "name": format!("Project {key}"), "kind": kind}))
        .await;
    response.assert_created();
    response.json()
}

async fn task_type(app: &Application, who: &Account, key: &str) -> i64 {
    let config = app
        .get(format!("/projects/{key}/config"))
        .acting_as(who)
        .await;
    config.assert_ok();
    config.json()["types"]
        .as_array()
        .and_then(|types| types.iter().find(|t| t["name"] == "Task"))
        .and_then(|t| t["id"].as_i64())
        .expect("task type")
}

async fn issue(app: &Application, who: &Account, key: &str, summary: &str) -> Value {
    let type_id = task_type(app, who, key).await;
    let response = app
        .post(format!("/projects/{key}/issues"))
        .acting_as(who)
        .from("/projects")
        .json(json!({"typeId": type_id, "summary": summary, "labels": [], "componentIds": [], "versionIds": []}))
        .await;
    response.assert_created();
    response.json()
}

#[laravel::test(app = support::suite_app)]
async fn a_project_goes_from_creation_to_a_commented_issue_on_the_board(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let created = project(&app, &alice, "WEB", "scrum").await;
    assert_eq!(created["key"], "WEB");

    let first = issue(&app, &alice, "WEB", "Build the login").await;
    assert_eq!(first["key"], "WEB-1");
    let second = issue(&app, &alice, "WEB", "Build the logout").await;
    assert_eq!(second["key"], "WEB-2");
    let id = first["id"].as_i64().expect("id");

    app.patch(format!("/projects/issue/{id}"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"summary": "Build the sign-in", "priority": 5, "description": doc("Details")}))
        .await
        .assert_ok()
        .assert_json(json!({"issue": {"summary": "Build the sign-in", "priority": 5}}));
    app.post(format!("/projects/issue/{id}/comments"))
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"body": doc("Looks good")}))
        .await
        .assert_created()
        .assert_json(json!({"comments": [{"bodyText": "Looks good"}]}));

    app.get("/projects/WEB/backlog")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("projects/Backlog")
        .equals("backlog.issues.0.key", "WEB-1");
    app.get("/projects/WEB/issues/WEB-1")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("projects/Issue")
        .equals("issue.issue.summary", "Build the sign-in");
    app.get("/projects")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("projects/Work")
        .has("projects.0");
}

#[laravel::test(app = support::suite_app)]
async fn viewers_cannot_edit_and_strangers_never_learn_that_a_project_exists(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let carol = support::member(&app, "carol", false).await;
    project(&app, &alice, "SEC", "kanban").await;
    let secret = issue(&app, &alice, "SEC", "Rotate the keys").await;
    let id = secret["id"].as_i64().expect("id");

    app.put("/projects/SEC/members")
        .acting_as(&alice)
        .from("/projects")
        .json(json!({"userId": bob.user.id, "role": "viewer"}))
        .await
        .assert_ok();

    app.get("/projects/SEC/board")
        .acting_as(&bob)
        .await
        .assert_ok();
    app.patch(format!("/projects/issue/{id}"))
        .acting_as(&bob)
        .from("/projects")
        .json(json!({"summary": "Hacked"}))
        .await
        .assert_status(403);
    app.post("/projects/SEC/issues")
        .acting_as(&bob)
        .from("/projects")
        .json(json!({"typeId": 1, "summary": "Nope", "labels": [], "componentIds": [], "versionIds": []}))
        .await
        .assert_status(403);

    app.get("/projects/SEC/board")
        .acting_as(&carol)
        .await
        .assert_status(404);
    app.get("/projects/SEC/issues/SEC-1")
        .acting_as(&carol)
        .await
        .assert_status(404);
    let hits = app.get("/projects/quick?q=keys").acting_as(&carol).await;
    hits.assert_ok();
    assert_eq!(hits.json()["issues"].as_array().map(Vec::len), Some(0));
    app.get("/projects/search?q=project%20%3D%20SEC")
        .acting_as(&carol)
        .await
        .assert_inertia()
        .equals("result.total", 0);
}

#[laravel::test(app = support::suite_app)]
async fn hostile_queries_are_answered_with_a_message_and_never_reach_sql(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    project(&app, &alice, "HOS", "kanban").await;
    issue(&app, &alice, "HOS", "Harmless").await;

    for query in [
        "summary ~ \"x\"; DROP TABLE issues; --",
        "project = HOS OR 1=1 --",
        "status = \"a' OR '1'='1\"",
        "((((((((((((((((((((((((((((((((project = HOS))))))))))))))))))))))))))))))))",
    ] {
        let response = app
            .get(format!("/projects/search?q={}", urlencoding(query)))
            .acting_as(&alice)
            .await;
        response.assert_ok();
    }
    let long = "a".repeat(5000);
    app.get(format!("/projects/search?q=summary%20~%20{long}"))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .has("error");
    app.get("/projects/search?q=project%20%3D%20HOS")
        .acting_as(&alice)
        .await
        .assert_inertia()
        .equals("result.total", 1);
}

fn urlencoding(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}
