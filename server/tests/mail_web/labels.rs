use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::{post_json, setup};

fn label(mailbox: i64, uid: i64, name: &str, value: bool) -> serde_json::Value {
    json!({ "mailboxId": mailbox, "uids": [uid], "threadId": null, "label": name, "value": value })
}

#[laravel::test(app = crate::support::app)]
async fn labels_are_set_listed_filtered_and_removed(app: Application) {
    let s = setup(&app).await;
    post_json(
        &app,
        &s.alice,
        "/mail/messages/labels",
        label(s.inbox, s.uid, "Big Deal", true),
    )
    .await
    .assert_no_content();
    let page = app.get("/mail").acting_as(&s.alice).await;
    page.assert_inertia()
        .equals("labels.0", "big-deal")
        .equals("list.rows.0.labels.0", "big-deal");
    let filtered = app
        .get("/mail/search?label=big-deal")
        .acting_as(&s.alice)
        .await;
    filtered.assert_inertia().has_count("list.rows", 1);
    let other = app
        .get("/mail/search?label=nothing")
        .acting_as(&s.alice)
        .await;
    other.assert_inertia().has_count("list.rows", 0);
    post_json(
        &app,
        &s.alice,
        "/mail/messages/labels",
        label(s.inbox, s.uid, "big-deal", false),
    )
    .await
    .assert_no_content();
    app.get("/mail")
        .acting_as(&s.alice)
        .await
        .assert_inertia()
        .has_count("labels", 0);
}

#[laravel::test(app = crate::support::app)]
async fn labels_stay_with_their_owner_and_must_be_plain_words(app: Application) {
    let s = setup(&app).await;
    post_json(
        &app,
        &s.bob,
        "/mail/messages/labels",
        label(s.inbox, s.uid, "mine", true),
    )
    .await
    .assert_not_found();
    post_json(
        &app,
        &s.alice,
        "/mail/messages/labels",
        label(s.inbox, s.uid, "mine", true),
    )
    .await
    .assert_no_content();
    app.get("/mail")
        .acting_as(&s.bob)
        .await
        .assert_inertia()
        .has_count("labels", 0);
    let bad = app
        .post("/mail/messages/labels")
        .acting_as(&s.alice)
        .header("Accept", "application/json")
        .json(label(s.inbox, s.uid, "a)b\\c", true))
        .await;
    bad.assert_status(422);
}
