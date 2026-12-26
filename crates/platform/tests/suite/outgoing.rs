use acloud_core::iam::By;
use acloud_core::outgoing::{Due, OutgoingServer, Reply};
use acloud_core::testing::set_email;

use crate::harness::{Env, NOTES, OTHER, install};

const ADA: &str = "ada@example.test";
const DOCUMENT: &str = r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Agreed","marks":[{"type":"bold"}]}]}]}"#;

async fn sending_env() -> Env {
    let env = Env::new().await;
    set_email(&env.cloud.db, env.ada, ADA).await.unwrap();
    env.cloud
        .outgoing
        .set_server(&OutgoingServer {
            host: "smtp.example.test".to_owned(),
            port: 587,
            username: String::new(),
            password_sealed: None,
            sender: "cloud@example.test".to_owned(),
        })
        .await
        .unwrap();
    env
}

fn id_of(line: &str) -> String {
    let shown = line.strip_prefix("ok:").unwrap_or_else(|| panic!("{line}"));
    shown.split(':').next().unwrap().to_owned()
}

async fn claimed(env: &Env) -> Due {
    env.cloud.outgoing.claim().await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_sends_under_the_confirmed_address_only() {
    let env = sending_env().await;

    let own = env
        .notes(&[
            &["identities"],
            &["send", "ben@example.test", "x@example.net", "Hi", "a"],
            &["send", ADA, "not an address", "Hi", "b"],
        ])
        .await;
    let bob = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[&["identities"], &["send", ADA, "x@example.net", "Hi", "a"]],
        )
        .await;

    assert_eq!(own[0], format!("ok:Ada Lovelace|{ADA}|true"));
    assert_eq!(own[1], "err:denied:");
    assert!(own[2].starts_with("err:invalid:"), "{}", own[2]);
    assert_eq!(bob, ["ok:", "err:denied:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_can_be_sent_before_a_server_is_set_up() {
    let env = Env::new().await;
    set_email(&env.cloud.db, env.ada, ADA).await.unwrap();

    let lines = env
        .notes(&[&["identities"], &["send", ADA, "x@example.net", "Hi", "a"]])
        .await;

    assert_eq!(lines[0], "ok:");
    assert!(lines[1].starts_with("err:unavailable:"), "{}", lines[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_waits_for_its_undo_time_once_per_key_and_can_be_taken_back() {
    let env = sending_env().await;
    let send: &[&str] = &["send", ADA, "x@example.net", "Hi", "one"];

    let sent = env.notes(&[send, send]).await;
    let id = id_of(&sent[0]);
    let early = env.cloud.outgoing.claim().await.unwrap();
    let other = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[&["submissions", &id], &["cancel", &id]],
        )
        .await;
    let taken = env.notes(&[&["cancel", &id], &["submissions", &id]]).await;

    assert_eq!(sent[0], format!("ok:{id}:waiting:x@example.net=pending="));
    assert_eq!(sent[0], sent[1]);
    assert!(early.is_none());
    assert_eq!(other, ["ok:", "err:not-found:"]);
    assert_eq!(taken, ["ok:", "ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_learns_what_became_of_each_recipient() {
    let env = sending_env().await;
    let to = "bad@example.net,good@example.net";
    let sent = env.notes(&[&["send-now", ADA, to, "Hi", "one"]]).await;
    let id = id_of(&sent[0]);

    let due = claimed(&env).await;
    let attempt = vec![Reply::Refused("550 unknown".to_owned()), Reply::Accepted];
    env.cloud.outgoing.settle(due, attempt).await.unwrap();
    let lines = env.notes(&[&["submissions", &id], &["cancel", &id]]).await;

    let expected =
        format!("ok:{id}:sent:bad@example.net=failed=550 unknown+good@example.net=delivered=");
    assert_eq!(lines[0], expected);
    assert!(lines[1].starts_with("err:conflict:"), "{}", lines[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_written_document_and_a_stored_file_travel_with_the_message() {
    let env = sending_env().await;
    let upload: &[&str] = &["upload", "a.txt", "hello world"];
    let kept = env.notes(&[upload, &["keep-last"]]).await;
    let blob = kept[0]
        .strip_prefix("ok:")
        .and_then(|line| line.split(' ').next())
        .unwrap()
        .to_owned();

    let sent = env
        .notes(&[
            &["send-document", ADA, "x@example.net", DOCUMENT, "one"],
            &["send-blob", ADA, "x@example.net", &blob, "two"],
        ])
        .await;
    let foreign = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[&["send-blob", ADA, "x@example.net", &blob, "two"]],
        )
        .await;
    let written = String::from_utf8(claimed(&env).await.content).unwrap();
    let attached = String::from_utf8(claimed(&env).await.content).unwrap();

    assert!(sent.iter().all(|line| line.starts_with("ok:")), "{sent:?}");
    assert_eq!(foreign, ["err:not-found:"]);
    assert!(written.contains("<b>Agreed</b>"), "{written}");
    assert!(attached.contains("a.txt"), "{attached}");
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_of_a_removed_app_is_not_sent_and_what_fell_due_meanwhile_never_is() {
    let env = sending_env().await;
    env.notes(&[&["send-now", ADA, "x@example.net", "Hi", "due"]])
        .await;
    env.remove(NOTES).await;
    let while_removed = env.cloud.outgoing.claim().await.unwrap();

    install(&env.cloud, NOTES).await;
    let installed_again = env.cloud.outgoing.claim().await.unwrap();

    assert!(while_removed.is_none());
    assert!(installed_again.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_of_an_app_that_is_switched_off_waits_until_it_is_on_again() {
    let env = sending_env().await;
    env.notes(&[&["send-now", ADA, "x@example.net", "Hi", "due"]])
        .await;
    let plugins = &env.cloud.plugins;

    plugins
        .installer
        .want(NOTES, false, &By::System("test"))
        .await
        .unwrap();
    let while_off = env.cloud.outgoing.claim().await.unwrap();
    plugins
        .installer
        .want(NOTES, true, &By::System("test"))
        .await
        .unwrap();
    let on_again = env.cloud.outgoing.claim().await.unwrap();

    assert!(while_off.is_none());
    assert!(on_again.is_some());
}
