use crate::support;
use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test(app = support::app)]
async fn only_administrators_reach_the_mail_domain_routes(app: Application) {
    let member = support::member(&app, "alice", false).await;
    support::member(&app, "root", true).await;

    app.get("/admin/mail")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post("/admin/mail/domains")
        .acting_as(&member)
        .json(json!({ "name": "here.example" }))
        .await
        .assert_forbidden();
}

async fn add(app: &Application, admin: &app::support::Account, name: &str) -> TestResponse {
    app.post("/admin/mail/domains")
        .acting_as(admin)
        .json(json!({ "name": name }))
        .await
}

#[laravel::test(app = support::app)]
async fn a_new_domain_is_lowercased_enabled_and_has_no_key(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let created = add(&app, &admin, "Here.Example").await;
    created.assert_status(201);
    assert_eq!(created.json()["name"], "here.example");
    assert_eq!(created.json()["isEnabled"], true);
    assert!(created.json()["dkimSelector"].is_null());
}

#[laravel::test(app = support::app)]
async fn duplicate_and_malformed_domain_names_are_refused_as_field_errors(app: Application) {
    let admin = support::member(&app, "root", true).await;
    add(&app, &admin, "here.example").await.assert_status(201);
    let duplicate = add(&app, &admin, "here.example").await;
    duplicate.assert_status(422);
    assert_eq!(duplicate.json()["code"], "already_exists");
    add(&app, &admin, "not a host").await.assert_status(422);
}

#[laravel::test(app = support::app)]
async fn a_domain_is_switched_off_listed_and_removed(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let id = add(&app, &admin, "here.example").await.json()["id"]
        .as_i64()
        .expect("id");
    let switched = app
        .put(format!("/admin/mail/domains/{id}"))
        .acting_as(&admin)
        .json(json!({ "isEnabled": false }))
        .await;
    assert_eq!(switched.json()["isEnabled"], false);
    app.get("/admin/mail")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Mail")
        .has("domains.0.name")
        .equals("domains.0.isEnabled", false);
    app.delete(format!("/admin/mail/domains/{id}"))
        .acting_as(&admin)
        .await
        .assert_status(204);
    app.get("/admin/mail")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("domains", 0);
}

#[laravel::test(app = support::app)]
async fn a_generated_dkim_key_adds_its_record_and_the_same_records_come_back_later(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    let id = add(&app, &admin, "here.example").await.json()["id"]
        .as_i64()
        .expect("id");
    let path = format!("/admin/mail/domains/{id}");
    let before = app.get(format!("{path}/records")).acting_as(&admin).await;
    assert_eq!(
        before.json()["records"].as_array().expect("records").len(),
        3
    );
    let keyed = app.post(format!("{path}/dkim")).acting_as(&admin).await;
    keyed.assert_ok();
    let records = keyed.json()["records"].clone();
    assert_eq!(records.as_array().expect("records").len(), 4);
    let selector = keyed.json()["domain"]["dkimSelector"]
        .as_str()
        .expect("selector")
        .to_owned();
    let dkim = records
        .as_array()
        .expect("records")
        .iter()
        .find(|record| record["purpose"] == "dkim")
        .expect("dkim record")
        .clone();
    assert_eq!(dkim["name"], format!("{selector}._domainkey.here.example"));
    assert!(
        dkim["value"]
            .as_str()
            .expect("value")
            .starts_with("v=DKIM1; k=rsa; p=")
    );
    let again = app.get(format!("{path}/records")).acting_as(&admin).await;
    assert_eq!(again.json()["records"], records);
}

#[laravel::test(app = support::app)]
async fn the_private_key_is_stored_sealed_and_can_be_removed(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let id = add(&app, &admin, "here.example").await.json()["id"]
        .as_i64()
        .expect("id");
    let path = format!("/admin/mail/domains/{id}/dkim");
    app.post(&path).acting_as(&admin).await.assert_ok();
    let cloud = app.resolve::<Cloud>().await;
    let sealed = cloud.mail.domain(id).await.expect("domain").dkim_key_sealed;
    assert!(!sealed.expect("sealed key").contains("PRIVATE KEY"));
    app.delete(&path).acting_as(&admin).await.assert_status(204);
    let cleared = cloud.mail.domain(id).await.expect("domain");
    assert!(cleared.dkim_selector.is_none() && cleared.dkim_key_sealed.is_none());
}

#[laravel::test(app = support::app)]
async fn a_second_key_retires_the_first_which_stays_published_during_the_overlap(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let id = add(&app, &admin, "here.example").await.json()["id"]
        .as_i64()
        .expect("id");
    let path = format!("/admin/mail/domains/{id}/dkim");
    let first = app.post(&path).acting_as(&admin).await;
    let first_selector = first.json()["domain"]["dkimSelector"]
        .as_str()
        .expect("selector")
        .to_owned();
    let second = app.post(&path).acting_as(&admin).await;
    let second_selector = second.json()["domain"]["dkimSelector"]
        .as_str()
        .expect("selector")
        .to_owned();
    assert_ne!(first_selector, second_selector);
    let records = second.json()["records"]
        .as_array()
        .expect("records")
        .clone();
    let retired = records
        .iter()
        .find(|record| record["purpose"] == "dkim-retired")
        .expect("retired record");
    assert_eq!(
        retired["name"],
        format!("{first_selector}._domainkey.here.example")
    );
    let old_value = first.json()["records"]
        .as_array()
        .expect("records")
        .iter()
        .find(|record| record["purpose"] == "dkim")
        .expect("first key")["value"]
        .clone();
    assert_eq!(retired["value"], old_value);
    assert!(retired["keepUntil"].as_i64().expect("keep until") > 0);
}
