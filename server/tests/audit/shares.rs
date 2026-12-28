use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::json;

use super::events::{events, make_folder};
use crate::support;

#[laravel::test(app = support::app)]
async fn the_trail_of_a_share_names_the_file_and_who_received_it(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let folder = make_folder(&app, &alice).await;

    let made = app
        .post(format!("/files/{folder}/shares"))
        .acting_as(&alice)
        .json(json!({ "grantee": { "kind": "user", "id": bob.user.id }, "role": "viewer" }))
        .await;
    made.assert_status(201);
    let share = made.json()["id"].as_i64().expect("a share");
    app.put(format!("/shares/{share}"))
        .acting_as(&alice)
        .json(json!({ "role": "editor", "expiresAt": null, "password": { "kind": "keep" } }))
        .await
        .assert_ok();
    app.delete(format!("/shares/{share}"))
        .acting_as(&alice)
        .await
        .assert_status(204);

    for action in ["share.create", "share.update", "share.delete"] {
        let found = events(&app, action).await;
        assert_eq!(found.len(), 1, "{action}");
        assert_eq!(found[0].object_label, "docs", "{action}");
        let with = found[0].details.0.get("with").map(String::as_str);
        assert_eq!(with, Some("bob"), "{action}");
    }
}
