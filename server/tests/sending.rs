#![expect(clippy::expect_used)]

use crate::support;

use acloud_base::Ask;
use acloud_base::audit::{Filter, Recorded, search};
use acloud_core::Cloud;
use acloud_core::testing::aging;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

mod mail_server;

use mail_server::mail_server;

const SECRET: &str = "smtp-secret-value";
const PAGE: &str = "/admin/sending";
const PROBE: &str = "/admin/sending/test";

fn form(host: &str, port: u16, username: &str, password: Option<&str>) -> Value {
    json!({"host": host, "port": port, "username": username, "password": password, "sender": "cloud@example.org"})
}

async fn save(app: &Application, admin: &Account, form: Value) {
    app.put(PAGE)
        .acting_as(admin)
        .with_session(crate::support::confirmed())
        .from(PAGE)
        .json(form)
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_without_errors();
}

#[laravel::test(app = support::app)]
async fn only_administrators_reach_the_mail_server(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    app.get(PAGE).acting_as(&alice).await.assert_forbidden();
    app.put(PAGE)
        .acting_as(&alice)
        .with_session(crate::support::confirmed())
        .json(form("relay.example.org", 587, "", None))
        .await
        .assert_forbidden();
    app.post(PROBE)
        .acting_as(&alice)
        .with_session(crate::support::confirmed())
        .json(json!({"to": "ann@example.org"}))
        .await
        .assert_forbidden();
    app.delete(PAGE)
        .acting_as(&alice)
        .with_session(crate::support::confirmed())
        .await
        .assert_forbidden();
}

async fn trail(app: &Application) -> Vec<Recorded> {
    let cloud = app.resolve::<Cloud>().await;
    let filter = Filter {
        action: Some("admin.sending.".to_owned()),
        ..Filter::default()
    };
    let c = &mut *cloud.connection().await.expect("a connection");
    let found = search(c, &filter, &Ask::first(10)).await;
    found.expect("the trail").items
}

#[laravel::test(app = support::app)]
async fn every_change_of_the_mail_server_says_who_and_where_to_but_not_the_password(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    save(
        &app,
        &admin,
        form("relay.example.org", 465, "login", Some(SECRET)),
    )
    .await;
    app.put(PAGE)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(form("not a host", 465, "", None))
        .await
        .assert_status(422);
    app.delete(PAGE)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_redirect();

    let rows = trail(&app).await;
    let said: Vec<_> = rows
        .iter()
        .map(|row| (row.action.as_str(), row.outcome.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("admin.sending.remove", "ok"),
            ("admin.sending.set", "fail"),
            ("admin.sending.set", "ok"),
        ]
    );
    for row in [&rows[0], &rows[2]] {
        assert_eq!(row.actor_name, "root");
        let details = serde_json::to_value(&row.details).expect("details");
        let expected =
            json!({"host": "relay.example.org", "port": "465", "sender": "cloud@example.org"});
        assert_eq!(details, expected);
    }
    assert!(!format!("{rows:?}").contains(SECRET));
}

#[laravel::test(app = support::app)]
async fn the_password_is_stored_sealed_never_shown_and_kept_for_the_same_login(app: Application) {
    let admin = support::member(&app, "root", true).await;
    save(
        &app,
        &admin,
        form("SMTP-Relay.brevo.com.", 587, "first", Some(SECRET)),
    )
    .await;
    let cloud = app.resolve::<Cloud>().await;
    let raw = acloud_core::testing::settings::stored(&cloud.base, "outgoing.server")
        .await
        .expect("read");
    assert!(!raw.expect("stored").contains(SECRET));
    let page = app.get(PAGE).acting_as(&admin).await;
    page.assert_ok()
        .assert_inertia()
        .equals("server.host", "smtp-relay.brevo.com")
        .equals("server.hasPassword", true);
    assert!(!page.text().contains(SECRET));

    save(
        &app,
        &admin,
        form("smtp-relay.brevo.com", 465, "first", None),
    )
    .await;
    app.get(PAGE)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("server.port", 465)
        .equals("server.hasPassword", true);
    for changed in [
        form("smtp-relay.brevo.com", 465, "second", None),
        form("elsewhere.example.org", 465, "first", None),
    ] {
        app.put(PAGE)
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .from(PAGE)
            .json(changed)
            .header("accept", support::VISIT)
            .await
            .assert_redirect_back_with_errors(&["password"]);
    }
}

#[laravel::test(app = support::app)]
async fn a_wrong_host_or_sender_is_refused_and_no_user_name_means_no_login(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mut no_sender = form("relay.example.org", 587, "", None);
    no_sender["sender"] = json!("nobody");
    for (field, refused) in [
        ("host", form("not a host", 587, "", Some(SECRET))),
        ("sender", no_sender),
    ] {
        app.put(PAGE)
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .from(PAGE)
            .json(refused)
            .header("accept", support::VISIT)
            .await
            .assert_redirect_back_with_errors(&[field])
            .assert_session_missing_input("password");
    }
    save(
        &app,
        &admin,
        form("relay.example.org", 25, "", Some(SECRET)),
    )
    .await;
    app.get(PAGE)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("server.hasPassword", false);
}

#[laravel::test(app = support::app)]
async fn the_test_needs_a_server_and_says_why_one_does_not_answer(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let to = json!({"to": "ann@example.org"});
    app.post(PROBE)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from(PAGE)
        .json(to.clone())
        .header("accept", support::VISIT)
        .await
        .assert_redirect_back_with_errors(&["server"]);
    save(&app, &admin, form("localhost", 1, "", None)).await;
    let probe = app
        .post(PROBE)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from(PAGE)
        .json(to)
        .header("accept", support::VISIT)
        .await;
    probe.assert_redirect_back_without_errors();
    let page = app
        .get(PAGE)
        .acting_as(&admin)
        .with_cookies_from(&probe)
        .await;
    page.assert_inertia().flash("sendingTest.ok", false);
    assert!(
        page.text().contains("localhost did not answer"),
        "{}",
        page.text()
    );
    app.delete(PAGE)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from(PAGE)
        .await
        .assert_redirect_back();
    let cloud = app.resolve::<Cloud>().await;
    let c = &mut *cloud.connection().await.expect("connection");
    assert!(acloud_mail::server(c).await.expect("read").is_none());
}

fn was_sent_encrypted(seen: &[String]) {
    assert_eq!(seen[1], "open STARTTLS", "{seen:?}");
    assert_eq!(
        seen.iter().filter(|line| line.starts_with("open")).count(),
        2
    );
    for expected in [
        "tls EHLO cloud.example.org",
        "tls MAIL FROM:<cloud@example.org>",
        "tls Subject: Lunch",
        "tls ..",
    ] {
        assert!(
            seen.iter().any(|line| line == expected),
            "{expected}: {seen:?}"
        );
    }
    assert!(seen.iter().any(|line| line.starts_with("tls AUTH PLAIN ")));
}

#[laravel::test(app = support::app)]
async fn a_due_message_goes_out_encrypted_and_each_recipient_gets_its_own_answer(app: Application) {
    let server = mail_server(true).await;
    let relay = server.is_set_up(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    let to = ["bob@example.net", "gone@example.net", "busy@example.net"];
    let id = aging::queue_message(&cloud.db, ann, &to)
        .await
        .expect("queue");

    assert_eq!(relay.send_due("server-one").await.expect("send"), 1);

    let (state, statuses, details) = aging::message_statuses(&cloud.db, id)
        .await
        .expect("statuses");
    assert_eq!(state, "sending");
    assert_eq!(statuses, ["delivered", "failed", "pending"]);
    assert!(details[1].contains("nobody here"), "{details:?}");
    was_sent_encrypted(&server.seen());
}

#[laravel::test(app = support::app)]
async fn a_server_without_encryption_gets_neither_the_login_nor_the_message(app: Application) {
    let server = mail_server(false).await;
    let relay = server.is_set_up(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    let id = aging::queue_message(&cloud.db, ann, &["bob@example.net"])
        .await
        .expect("queue");

    relay.send_due("server-one").await.expect("send");

    let (state, statuses, details) = aging::message_statuses(&cloud.db, id)
        .await
        .expect("statuses");
    assert_eq!(
        (state.as_str(), statuses[0].as_str()),
        ("sending", "pending")
    );
    assert!(
        details[0].contains("does not offer STARTTLS"),
        "{details:?}"
    );
    let seen = server.seen();
    assert!(
        seen.iter().all(|line| line.starts_with("open EHLO")),
        "{seen:?}"
    );
}

#[laravel::test(app = support::app)]
async fn a_server_with_an_unknown_certificate_gets_nothing(app: Application) {
    let server = mail_server(true).await;
    server.is_set_up(&app).await;
    let admin = support::member(&app, "second", true).await;

    let probe = app
        .post(PROBE)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from(PAGE)
        .json(json!({"to": "ann@example.org"}))
        .header("accept", support::VISIT)
        .await;
    probe.assert_redirect_back_without_errors();

    app.get(PAGE)
        .acting_as(&admin)
        .with_cookies_from(&probe)
        .await
        .assert_inertia()
        .flash("sendingTest.ok", false);
    let seen = server.seen();
    assert!(seen.iter().all(|line| line.starts_with("open")), "{seen:?}");
}

#[laravel::test(app = support::app)]
async fn without_a_server_messages_wait(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    let id = aging::queue_message(&cloud.db, ann, &["bob@example.net"])
        .await
        .expect("queue");

    app.tick("outgoing-messages").await.expect("the tick runs");

    let (state, ..) = aging::message_statuses(&cloud.db, id).await.expect("state");
    assert_eq!(state, "waiting");
}
