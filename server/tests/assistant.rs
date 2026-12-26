#![expect(clippy::expect_used)]

use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, RuleFields};
use app::support::Account;
use laravel::testing::prelude::*;

use crate::support;

async fn model_that_wants_photos() -> String {
    let answer = |axum::Json(body): axum::Json<serde_json::Value>| async move {
        let has_result = body["messages"].to_string().contains("\"tool\"");
        let call = json!([{"function": {"name": "find_photos", "arguments": {"query": "photo"}}}]);
        axum::Json(if has_result {
            json!({"message": {"content": "done"}})
        } else {
            json!({"message": {"content": "", "tool_calls": call}})
        })
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
    let listener = listener.expect("listener");
    let address = listener.local_addr().expect("address");
    let router = axum::Router::new().route("/api/chat", axum::routing::post(answer));
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://{address}")
}

async fn put_photo(cloud: &Cloud, person: i64) {
    let root = cloud.files.root(person).await.expect("root").node.id;
    let bytes = bytes::Bytes::from_static(b"picture");
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes)]);
    let (blob, _) = cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .expect("blob");
    let photo = acloud_core::files::Put::new(root, "photo.png", blob);
    cloud.files.put(person, photo).await.expect("photo");
}

async fn pictures_shown(app: &Application, person: &Account) -> usize {
    let asked = json!({
        "messages": [{"role": "user", "content": "photos"}],
        "context": {"app": "files", "path": "/files"},
    });
    let answer = app.post("/ai/chat").acting_as(person).json(asked).await;
    let answer = answer.assert_ok().json();
    assert_eq!(answer["toolCalls"][0]["ok"], true, "{answer}");
    answer["images"].as_array().expect("images").len()
}

#[laravel::test(app = support::app)]
async fn the_assistant_shows_no_picture_its_person_may_not_read(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let person = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    put_photo(&cloud, person.user.id).await;
    let settings = json!({
        "enabled": true, "provider": "ollama", "model": "m",
        "endpoint": model_that_wants_photos().await,
        "clearApiKey": false, "confirmation": "write_only",
        "disabledApps": [], "allowExternalMcp": false,
    });
    app.put("/admin/ai")
        .acting_as(&admin)
        .from("/admin/ai")
        .json(settings)
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(pictures_shown(&app, &person).await, 1);

    let rule = RuleFields {
        name: "No reading".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    let made = cloud.iam.create_rule(&cloud.by(admin.user.id), &rule).await;
    made.expect("rule");
    assert_eq!(pictures_shown(&app, &person).await, 0);
}
