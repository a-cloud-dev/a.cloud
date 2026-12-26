use std::time::{Duration, Instant};

use acloud_base::audit::{Filter, Recorded, search};
use acloud_base::refusals::{Refusal, Refusals};
use acloud_base::{Actor, Ask, Db, Result};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

const SOON: Duration = Duration::from_secs(5);
const BRIEF: Duration = Duration::from_millis(20);

fn refusal(actor: Actor) -> Refusal {
    Refusal {
        actor,
        action: "files.share.link".to_owned(),
        kind: "system",
        object: 0,
        rule: Some(7),
        reason: "the rule \"No links\"".to_owned(),
    }
}

async fn written(db: &Db) -> Result<Vec<Recorded>> {
    let mut c = db.connection().await?;
    let found = search(&mut c, &Filter::default(), &Ask::first(100)).await?;
    Ok(found.items)
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_first_refusal_is_written_at_once_and_equal_ones_as_one_row(pool: PgPool) {
    let db = Db::new(pool);
    let refusals = Refusals::new(db.clone());

    refusals.note(refusal(Actor::Link(5)));
    let asked = Instant::now();
    while written(&db).await.expect("the audit trail").is_empty() && asked.elapsed() < SOON {
        tokio::time::sleep(BRIEF).await;
    }
    assert_eq!(written(&db).await.expect("the audit trail").len(), 1);
    for _ in 0..3 {
        refusals.note(refusal(Actor::Link(5)));
    }
    refusals.drain().await;

    let rows = written(&db).await.expect("the audit trail");
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].details.0.get("times").map(String::as_str),
        Some("3")
    );
    assert!(rows.iter().all(|row| row.actor_id.is_none()));
    assert!(rows.iter().all(|row| row.actor_name == "visitor of link 5"));
    assert_eq!(refusals.missed(), 0);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_flood_neither_waits_nor_goes_uncounted_and_a_stop_ends_in_time(
    _: PgPoolOptions,
    options: PgConnectOptions,
) {
    let pool = PgPoolOptions::new().max_connections(1);
    let db = Db::new(pool.connect_with(options).await.expect("a pool"));
    let refusals = Refusals::new(db.clone());
    let held = db.connection().await.expect("the only connection");

    let asked = Instant::now();
    for person in 0..5000 {
        refusals.note(refusal(Actor::Person(person)));
    }
    assert!(asked.elapsed() < Duration::from_secs(1));
    assert!(refusals.missed() >= 5000 - 1025);

    let stopping = Instant::now();
    refusals.drain().await;
    assert!(stopping.elapsed() < Duration::from_secs(4));

    drop(held);
    refusals.drain().await;
    refusals.drain().await;
    let rows = written(&db).await.expect("the audit trail");
    let told: Vec<u64> = rows
        .iter()
        .filter(|row| row.action == "audit.overflow")
        .map(|row| row.object_label.parse().expect("a number"))
        .collect();
    assert_eq!(told, [refusals.missed()]);
}
