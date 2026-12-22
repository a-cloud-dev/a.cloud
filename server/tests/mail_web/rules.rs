use acloud_core::mail::Role;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::{box_id, post_json, setup};

fn rule(target: Option<i64>) -> serde_json::Value {
    json!({ "field": "subject", "contains": "Quarterly", "action": if target.is_some() { "move" } else { "star" }, "targetId": target, "enabled": true })
}

#[laravel::test(app = crate::support::app)]
async fn rules_are_kept_per_person_and_come_with_the_page(app: Application) {
    let s = setup(&app).await;
    let created = post_json(&app, &s.alice, "/mail/rules", rule(None)).await;
    created.assert_status(201);
    let id = created.json()["id"].as_i64().expect("id");
    app.get("/mail")
        .acting_as(&s.alice)
        .await
        .assert_inertia()
        .has_count("rules", 1)
        .equals("rules.0.contains", "Quarterly");
    app.get("/mail")
        .acting_as(&s.bob)
        .await
        .assert_inertia()
        .has_count("rules", 0);
    let changed = app.put(format!("/mail/rules/{id}")).acting_as(&s.alice).json(json!({ "field": "from", "contains": "carol", "action": "read", "targetId": null, "enabled": false })).await;
    changed.assert_ok();
    assert_eq!(changed.json()["enabled"], false);
    app.put(format!("/mail/rules/{id}"))
        .acting_as(&s.bob)
        .json(rule(None))
        .await
        .assert_not_found();
    app.delete(format!("/mail/rules/{id}"))
        .acting_as(&s.bob)
        .await
        .assert_not_found();
    app.delete(format!("/mail/rules/{id}"))
        .acting_as(&s.alice)
        .await
        .assert_no_content();
}

#[laravel::test(app = crate::support::app)]
async fn a_rule_cannot_move_mail_into_the_folder_of_another_person(app: Application) {
    let s = setup(&app).await;
    let bobs = box_id(&s.cloud, s.bob.user.id, Role::Archive).await;
    post_json(&app, &s.alice, "/mail/rules", rule(Some(bobs)))
        .await
        .assert_not_found();
}

#[laravel::test(app = crate::support::app)]
async fn the_vacation_answer_is_saved_per_person(app: Application) {
    let s = setup(&app).await;
    let away = json!({ "enabled": true, "subject": "Away", "body": "Back soon", "startsAt": null, "endsAt": 4_000_000_000_i64 });
    let saved = app
        .put("/mail/vacation")
        .acting_as(&s.alice)
        .json(away)
        .await;
    saved.assert_ok();
    assert_eq!(saved.json()["subject"], "Away");
    app.get("/mail")
        .acting_as(&s.alice)
        .await
        .assert_inertia()
        .equals("vacation.enabled", true)
        .equals("vacation.body", "Back soon");
    app.get("/mail")
        .acting_as(&s.bob)
        .await
        .assert_inertia()
        .equals("vacation.enabled", false);
    let backwards =
        json!({ "enabled": true, "subject": "", "body": "x", "startsAt": 20, "endsAt": 10 });
    app.put("/mail/vacation")
        .acting_as(&s.alice)
        .header("Accept", "application/json")
        .json(backwards)
        .await
        .assert_status(422);
}
