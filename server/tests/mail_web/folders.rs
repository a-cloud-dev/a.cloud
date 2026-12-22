use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::{post_json, setup};

async fn make(app: &Application, who: &app::support::Account, name: &str) -> i64 {
    let created = post_json(app, who, "/mail/folders", json!({ "name": name })).await;
    created.assert_status(201);
    created.json()["id"].as_i64().expect("id")
}

#[laravel::test(app = crate::support::app)]
async fn folders_are_created_nested_renamed_and_deleted(app: Application) {
    let s = setup(&app).await;
    let me = &s.alice;
    let parent = make(&app, me, "Projects").await;
    let child = make(&app, me, "Projects/2026").await;
    app.get("/mail")
        .acting_as(me)
        .await
        .assert_inertia()
        .has_count("mailboxes", 8);
    let renamed = app
        .put(format!("/mail/folders/{parent}"))
        .acting_as(me)
        .json(json!({ "name": "Work" }))
        .await;
    renamed.assert_ok();
    assert_eq!(renamed.json()["name"], "Work");
    let page = app.get("/mail").acting_as(me).await;
    page.assert_inertia().has_count("mailboxes", 8).contains(
        "mailboxes",
        json!({ "id": child, "name": "Work/2026", "role": null, "total": 0, "unseen": 0 }),
    );
    let json_header = ("Accept", "application/json");
    let twice = post_json(&app, me, "/mail/folders", json!({ "name": "Work" })).await;
    assert!(twice.status().as_u16() == 422 || twice.status().as_u16() == 302);
    app.delete(format!("/mail/folders/{parent}"))
        .acting_as(me)
        .header(json_header.0, json_header.1)
        .await
        .assert_status(422);
    app.delete(format!("/mail/folders/{child}"))
        .acting_as(me)
        .await
        .assert_no_content();
    app.delete(format!("/mail/folders/{parent}"))
        .acting_as(me)
        .await
        .assert_no_content();
    app.put(format!("/mail/folders/{}", s.inbox))
        .acting_as(me)
        .header(json_header.0, json_header.1)
        .json(json!({ "name": "Mine" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = crate::support::app)]
async fn messages_move_into_folders_and_never_into_the_folders_of_another_person(app: Application) {
    let s = setup(&app).await;
    let mine = make(&app, &s.alice, "Receipts").await;
    let theirs = make(&app, &s.bob, "Secret").await;
    let move_to = |target: i64| json!({ "mailboxId": s.inbox, "uids": [s.uid], "threadId": null, "to": "folder", "targetId": target });
    post_json(&app, &s.alice, "/mail/messages/move", move_to(theirs))
        .await
        .assert_not_found();
    post_json(&app, &s.alice, "/mail/messages/move", move_to(mine))
        .await
        .assert_no_content();
    let page = app
        .get(format!("/mail/folders/{mine}"))
        .acting_as(&s.alice)
        .await;
    page.assert_inertia()
        .has_count("list.rows", 1)
        .equals("list.rows.0.subject", "Quarterly report");
    let bob_page = app
        .get(format!("/mail/folders/{theirs}"))
        .acting_as(&s.bob)
        .await;
    bob_page.assert_inertia().has_count("list.rows", 0);
}

#[laravel::test(app = crate::support::app)]
async fn a_person_cannot_rename_or_delete_the_folders_of_another_person(app: Application) {
    let s = setup(&app).await;
    let mine = make(&app, &s.alice, "Private").await;
    let rename = app
        .put(format!("/mail/folders/{mine}"))
        .acting_as(&s.bob)
        .json(json!({ "name": "Taken" }))
        .await;
    rename.assert_not_found();
    app.delete(format!("/mail/folders/{mine}"))
        .acting_as(&s.bob)
        .await
        .assert_not_found();
    app.delete(format!("/mail/folders/{mine}"))
        .acting_as(&s.alice)
        .await
        .assert_no_content();
}
