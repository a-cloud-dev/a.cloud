#![expect(clippy::unwrap_used)]

use acloud_base::Db;
use acloud_base::secret::unix_now;
use acloud_mail::{
    Due, Letter, MAX_ATTEMPTS, Order, Owner, Reply, Server, claim, put, release, server,
    set_server, settle,
};
use sqlx::PgPool;

const PERSON: &str = "INSERT INTO users (username, display_name, password, created_at)
    VALUES ('ann', 'Ann', '!', 0) RETURNING id";
const APP: &str = "INSERT INTO plugins
    (id, version, runtime, manifest_json, installed_at, updated_at)
    VALUES ('testing', '1.0.0', 'component', '{}', 0, 0) ON CONFLICT (id) DO NOTHING";
const KEY: &str = "SELECT 'message ' || count(*) FROM outgoing_messages";

async fn queued(db: &PgPool, recipients: &[&str]) -> i64 {
    let found = sqlx::query_scalar("SELECT id FROM users WHERE username = 'ann'");
    let ann = match found.fetch_optional(db).await.unwrap() {
        Some(ann) => ann,
        None => sqlx::query_scalar(PERSON).fetch_one(db).await.unwrap(),
    };
    change(db, APP).await;
    let key: String = sqlx::query_scalar(KEY).fetch_one(db).await.unwrap();
    let letter = Letter {
        subject: "Lunch".to_owned(),
        recipients: recipients.iter().map(|&to| to.to_owned()).collect(),
        content: b"Subject: Lunch\n\nAt noon.\n.\n".to_vec(),
    };
    let order = Order {
        key: &key,
        send_at: None,
        undo_seconds: 0,
    };
    let owner = Owner {
        user: ann,
        app: "testing",
    };
    let c = &mut *db.acquire().await.unwrap();
    put(c, owner, letter, order).await.unwrap()
}

async fn change(db: &PgPool, statement: &str) {
    sqlx::raw_sql(statement).execute(db).await.unwrap();
}

async fn claimed(db: &PgPool) -> Option<Due> {
    claim(&mut db.acquire().await.unwrap(), "server-one")
        .await
        .unwrap()
}

async fn answered(db: &PgPool, due: &Due, attempt: Vec<Reply>) {
    let c = &mut *db.acquire().await.unwrap();
    settle(c, due, attempt).await.unwrap();
}

async fn state(db: &PgPool, id: i64) -> (String, Vec<String>, String, bool) {
    sqlx::query_as(
        "SELECT state, statuses, error, content IS NOT NULL FROM outgoing_messages WHERE id = $1",
    )
    .bind(id)
    .fetch_one(db)
    .await
    .unwrap()
}

async fn claim_again(db: &PgPool) -> Due {
    change(db, "UPDATE outgoing_messages SET claimed_until = 0").await;
    claimed(db).await.unwrap()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_message_for_now_is_due_in_every_part_of_a_second(db: PgPool) {
    for _ in 0..6 {
        let id = queued(&db, &["a@example.net"]).await;
        assert_eq!(claimed(&db).await.map(|due| due.id), Some(id));
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_message_is_claimed_when_due_and_by_one_worker_only(db: PgPool) {
    let later = queued(&db, &["x@example.net"]).await;
    let soon = unix_now() + 600;
    change(
        &db,
        &format!("UPDATE outgoing_messages SET send_at = {soon}"),
    )
    .await;
    let due = queued(&db, &["x@example.net"]).await;

    let first = claimed(&db).await;
    let second = claimed(&db).await;

    assert_eq!(first.map(|found| found.id), Some(due));
    assert!(second.is_none());
    assert_eq!(state(&db, later).await.0, "waiting");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn only_recipients_without_an_answer_are_tried_again(db: PgPool) {
    let id = queued(&db, &["a@example.net", "b@example.net"]).await;
    let due = claimed(&db).await.unwrap();

    let attempt = vec![Reply::Accepted, Reply::Later("451 busy".to_owned())];
    answered(&db, &due, attempt).await;

    assert!(claimed(&db).await.is_none());
    assert_eq!(state(&db, id).await.0, "sending");
    let again = claim_again(&db).await;
    assert_eq!(again.waiting(), ["b@example.net"]);
    answered(&db, &again, vec![Reply::Accepted]).await;
    let (state, statuses, _, has_content) = state(&db, id).await;
    assert_eq!(state, "sent");
    assert_eq!(statuses, ["delivered", "delivered"]);
    assert!(!has_content);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_message_no_server_takes_fails_with_the_last_answer(db: PgPool) {
    let id = queued(&db, &["a@example.net"]).await;

    for _ in 0..MAX_ATTEMPTS {
        let due = claim_again(&db).await;
        let attempt = vec![Reply::Later("451 busy".to_owned())];
        answered(&db, &due, attempt).await;
    }

    let (state, statuses, error, _) = state(&db, id).await;
    assert_eq!((state.as_str(), error.as_str()), ("failed", "451 busy"));
    assert_eq!(statuses, ["failed"]);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_disabled_person_sends_nothing(db: PgPool) {
    queued(&db, &["a@example.net"]).await;
    change(&db, "UPDATE users SET is_disabled = TRUE").await;

    assert!(claimed(&db).await.is_none());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_sender_must_be_an_address(db: PgPool) {
    let wrong = Server {
        host: "smtp.example.org".to_owned(),
        port: 587,
        username: String::new(),
        password_sealed: None,
        sender: "nobody".to_owned(),
    };

    let mut tx = Db::new(db.clone()).begin();

    assert!(set_server(&mut tx, &wrong).await.is_err());
    tx.commit().await.unwrap();
    let c = &mut *db.acquire().await.unwrap();
    assert!(server(c).await.unwrap().is_none());
}

const LATE: &str = "CREATE SCHEMA late;
    CREATE FUNCTION late.now() RETURNS timestamptz LANGUAGE sql STABLE
        AS 'SELECT pg_catalog.now() - interval ''1 hour''';";

async fn an_hour_behind_this_server(db: &PgPool) -> PgPool {
    change(db, LATE).await;
    let order = [("search_path", "late,pg_catalog,public")];
    let options = db.connect_options().as_ref().clone().options(order);
    PgPool::connect_with(options).await.unwrap()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_server_with_a_fast_clock_leaves_a_claimed_message_to_its_worker(db: PgPool) {
    queued(&db, &["a@example.net"]).await;
    let db = an_hour_behind_this_server(&db).await;
    change(
        &db,
        "UPDATE outgoing_messages SET send_at = 0, state = 'sending',
            claimed_until = extract(epoch FROM now())::bigint + 200",
    )
    .await;

    assert!(claimed(&db).await.is_none());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn who_lost_the_claim_on_a_message_settles_nothing(db: PgPool) {
    let id = queued(&db, &["a@example.net"]).await;
    let lost = claimed(&db).await.unwrap();
    let holds = claim_again(&db).await;

    answered(&db, &lost, vec![Reply::Refused("550 no".to_owned())]).await;

    assert_eq!(state(&db, id).await.0, "sending");
    answered(&db, &holds, vec![Reply::Accepted]).await;
    assert_eq!(state(&db, id).await.0, "sent");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_message_of_a_server_that_is_gone_is_taken_over_at_once(db: PgPool) {
    let id = queued(&db, &["a@example.net"]).await;
    let lost = claimed(&db).await.unwrap();
    let mut c = db.acquire().await.unwrap();

    assert_eq!(
        release(&mut c, &["server-two".to_owned()]).await.unwrap(),
        0
    );
    assert!(claimed(&db).await.is_none());
    assert_eq!(
        release(&mut c, &["server-one".to_owned()]).await.unwrap(),
        1
    );

    let holds = claimed(&db).await.unwrap();
    assert_eq!((holds.id, holds.id), (id, lost.id));
}
