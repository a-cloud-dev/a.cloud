#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::prelude::*;

fn fresh() -> serde_json::Value {
    json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } })
}

#[laravel::test(app = support::app)]
async fn the_agents_page_lists_access_and_the_endpoint(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Reports")
        .await
        .expect("folder");

    app.get("/account/agents")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("account/Agents")
        .equals("folders.0.name", "Reports")
        .has("endpoint")
        .has("tokens")
        .has("calls");
}

async fn reports_folder(cloud: &Cloud, user: i64) -> i64 {
    let root = cloud.files().root(user).await.expect("root");
    cloud
        .files()
        .create_dir(user, root.node.id, "Reports")
        .await
        .expect("folder")
        .node
        .id
}

#[laravel::test(app = support::app)]
async fn creating_access_returns_the_key_once_and_revoking_ends_it(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let folder = reports_folder(&cloud, alice.user.id).await;

    let body = json!({"name": "Claude", "write": true, "folderIds": [folder], "days": 365});
    let created = app
        .post("/account/agents")
        .acting_as(&alice)
        .with_session(fresh())
        .json(body)
        .await;
    created.assert_created();
    let body = created.json();
    let secret = body["secret"].as_str().expect("secret").to_owned();
    assert!(secret.starts_with("acm_"));
    assert_eq!(body["token"]["scopes"], json!(["read", "write"]));
    let id = body["token"]["id"].as_i64().expect("id");
    assert!(cloud.agents.authenticate(&secret).await.is_ok());

    app.delete(format!("/account/agents/{id}"))
        .acting_as(&alice)
        .from("/account/agents")
        .await
        .assert_redirect_back();
    assert!(cloud.agents.authenticate(&secret).await.is_err());
}

#[laravel::test(app = support::app)]
async fn another_person_can_neither_use_the_folders_nor_revoke_the_access(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let folder = reports_folder(&cloud, alice.user.id).await;
    let created = app
        .post("/account/agents")
        .acting_as(&alice)
        .with_session(fresh())
        .json(json!({"name": "Claude", "write": false, "folderIds": [folder], "days": 30}))
        .await;
    let secret = created.json()["secret"]
        .as_str()
        .expect("secret")
        .to_owned();
    let id = created.json()["token"]["id"].as_i64().expect("id");

    app.post("/account/agents")
        .acting_as(&bob)
        .with_session(fresh())
        .json(json!({"name": "Spy", "write": false, "folderIds": [folder], "days": 30}))
        .await
        .assert_not_found();
    app.delete(format!("/account/agents/{id}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    assert!(cloud.agents.authenticate(&secret).await.is_ok());
}

#[laravel::test(app = support::app)]
async fn an_open_browser_alone_cannot_create_a_long_lived_key(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let folder = reports_folder(&cloud, alice.user.id).await;
    let body = json!({"name": "Claude", "write": true, "folderIds": [folder], "days": 365});

    let refused = app
        .post("/account/agents")
        .acting_as(&alice)
        .json(body.clone())
        .await;
    refused.assert_status(422);
    assert_eq!(refused.json()["code"], "confirmation_required");
    assert!(
        cloud
            .agents
            .list(alice.user.id)
            .await
            .expect("list")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn wrong_agent_keys_count_as_failed_attempts(app: Application) {
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;
    let router = app::http::server::router(&app, &cloud);
    let mut answers = Vec::new();
    for _ in 0..41 {
        let peer: std::net::SocketAddr = "203.0.113.9:50000".parse().expect("peer");
        let request = axum::http::Request::post("/mcp")
            .header("host", "cloud.test")
            .header("authorization", "Bearer acm_nope")
            .extension(axum::extract::ConnectInfo(peer))
            .body(axum::body::Body::empty())
            .expect("request");
        let response = tower::ServiceExt::oneshot(router.clone(), request).await;
        answers.push(response.expect("response").status().as_u16());
    }

    assert_eq!((answers[0], answers[40]), (401, 429));
}

#[laravel::test(app = support::app)]
async fn the_key_of_an_administrators_agent_opens_no_route_that_changes_apps(app: Application) {
    let root = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let folder = reports_folder(&cloud, root.user.id).await;
    let body = json!({"name": "Claude", "write": true, "folderIds": [folder], "days": 30});
    let created = app
        .post("/account/agents")
        .acting_as(&root)
        .with_session(fresh())
        .json(body)
        .await
        .json();
    let secret = created["secret"].as_str().expect("secret").to_owned();
    app.boot().await.expect("boot");
    let router = app::http::server::router(&app, &cloud);

    for (method, path) in [
        ("POST", "/admin/plugins/components/activate"),
        ("POST", "/admin/plugins/components/rollback"),
        ("PUT", "/admin/plugins/components/grants"),
        ("PUT", "/admin/plugins/components/approvals"),
        ("PUT", "/admin/plugins/components/subscriptions"),
        ("PUT", "/admin/plugins/notes/component-desired"),
    ] {
        let peer: std::net::SocketAddr = "203.0.113.9:50000".parse().expect("peer");
        let request = axum::http::Request::builder()
            .method(method)
            .uri(path)
            .header("host", "cloud.test")
            .header("accept", "application/json")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {secret}"))
            .extension(axum::extract::ConnectInfo(peer))
            .body(axum::body::Body::from("{}"))
            .expect("request");
        let response = tower::ServiceExt::oneshot(router.clone(), request).await;
        let status = response.expect("response").status().as_u16();

        assert!(
            matches!(status, 401 | 403 | 419),
            "{method} {path}: {status}"
        );
    }
}
