use acloud_core::outgoing::{Due, MAX_ATTEMPTS, OutgoingServer, Reply};
use acloud_core::secret::unix_now;
use sqlx::PgPool;

use crate::common::{World, user, world};

async fn install(w: &World, app: &str) {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
         VALUES ($1, '1.0.0', 'component', '{}', 0, 0) ON CONFLICT (id) DO NOTHING",
    )
    .bind(app)
    .execute(&w.db)
    .await
    .unwrap();
}

async fn queued(w: &World, person: i64, recipients: &[&str], send_at: i64) -> i64 {
    install(w, "calendar").await;
    sqlx::query_scalar(
        "INSERT INTO outgoing_messages (user_id, plugin_id, key, subject, recipients, statuses,
            details, content, send_at, created_at)
         VALUES ($1, 'calendar', md5(random()::text), 'Lunch', $2,
            array_fill('pending'::text, ARRAY[cardinality($2)]),
            array_fill(''::text, ARRAY[cardinality($2)]), 'raw', $3, $3) RETURNING id",
    )
    .bind(person)
    .bind(recipients)
    .bind(send_at)
    .fetch_one(&w.db)
    .await
    .unwrap()
}

async fn state(w: &World, id: i64) -> (String, Vec<String>, String, bool) {
    sqlx::query_as(
        "SELECT state, statuses, error, content IS NOT NULL FROM outgoing_messages WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&w.db)
    .await
    .unwrap()
}

async fn claim_again(w: &World, id: i64) -> Due {
    sqlx::query("UPDATE outgoing_messages SET claimed_until = 0 WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    w.cloud.outgoing.claim().await.unwrap().unwrap()
}

#[sqlx::test]
async fn a_message_is_claimed_when_due_and_by_one_worker_only(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let later = queued(&w, ann, &["x@example.net"], unix_now() + 600).await;
    let due = queued(&w, ann, &["x@example.net"], unix_now() - 1).await;

    let first = w.cloud.outgoing.claim().await.unwrap();
    let second = w.cloud.outgoing.claim().await.unwrap();

    assert_eq!(first.map(|found| found.id), Some(due));
    assert!(second.is_none());
    assert_eq!(state(&w, later).await.0, "waiting");
}

#[sqlx::test]
async fn only_recipients_without_an_answer_are_tried_again(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let id = queued(&w, ann, &["a@example.net", "b@example.net"], 1).await;
    let due = w.cloud.outgoing.claim().await.unwrap().unwrap();

    let attempt = vec![Reply::Accepted, Reply::Later("451 busy".to_owned())];
    w.cloud.outgoing.settle(due, attempt).await.unwrap();

    assert!(w.cloud.outgoing.claim().await.unwrap().is_none());
    assert_eq!(state(&w, id).await.0, "sending");
    let again = claim_again(&w, id).await;
    assert_eq!(again.waiting(), ["b@example.net"]);
    w.cloud
        .outgoing
        .settle(again, vec![Reply::Accepted])
        .await
        .unwrap();
    let (state, statuses, _, has_content) = state(&w, id).await;
    assert_eq!(state, "sent");
    assert_eq!(statuses, ["delivered", "delivered"]);
    assert!(!has_content);
}

#[sqlx::test]
async fn a_message_no_server_takes_fails_with_the_last_answer(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let id = queued(&w, ann, &["a@example.net"], 1).await;

    for _ in 0..MAX_ATTEMPTS {
        let due = claim_again(&w, id).await;
        let attempt = vec![Reply::Later("451 busy".to_owned())];
        w.cloud.outgoing.settle(due, attempt).await.unwrap();
    }

    let (state, statuses, error, _) = state(&w, id).await;
    assert_eq!((state.as_str(), error.as_str()), ("failed", "451 busy"));
    assert_eq!(statuses, ["failed"]);
}

#[sqlx::test]
async fn a_disabled_person_sends_nothing(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    queued(&w, ann, &["a@example.net"], 1).await;
    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();

    assert!(w.cloud.outgoing.claim().await.unwrap().is_none());
}

#[sqlx::test]
async fn a_sender_must_be_an_address(db: PgPool) {
    let w = world(db);
    let server = OutgoingServer {
        host: "smtp.example.org".to_owned(),
        port: 587,
        username: String::new(),
        password_sealed: None,
        sender: "nobody".to_owned(),
    };

    assert!(w.cloud.outgoing.set_server(&server).await.is_err());
    assert!(w.cloud.outgoing.server().await.unwrap().is_none());
}
