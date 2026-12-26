use std::time::{Duration, Instant};

use acloud_base::rights::settle_newest;
use acloud_core::plugins::Verdict;
use sqlx::PgPool;

use crate::rights::{leased, staged};
use crate::support::{STORE, TestResult};

const CHECKS: usize = 400;
const SETTLES: usize = 20;

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let at = |percent: usize| samples[(samples.len() - 1) * percent / 100];
    println!("{label}: p50={:?} p99={:?}", at(50), at(99));
}

#[sqlx::test]
#[ignore = "benchmark"]
async fn rights_benchmark(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let rights = stage.world.plugins.rights();
    leased(&rights).await?;
    let mut after = Vec::with_capacity(CHECKS);
    for _ in 0..CHECKS {
        let actor = stage.actor();
        let started = Instant::now();
        let verdict = rights.hop(&actor, "middle", STORE).await?;
        after.push(started.elapsed());
        assert!(matches!(verdict, Verdict::Allowed(_)));
    }
    assert_eq!(rights.database_checks(), 0);
    let mut statements = Vec::with_capacity(CHECKS);
    for _ in 0..CHECKS {
        let started = Instant::now();
        sqlx::query("SELECT 1").execute(&stage.world.db).await?;
        statements.push(started.elapsed());
    }
    let mut settles = Vec::with_capacity(SETTLES);
    for round in 0..SETTLES {
        sqlx::query("UPDATE users SET is_admin = $1 WHERE id = $2")
            .bind(round % 2 == 0)
            .bind(stage.user)
            .execute(&stage.world.db)
            .await?;
        let started = Instant::now();
        settle_newest(&stage.world.db).await?;
        settles.push(started.elapsed());
    }
    report("one statement", statements);
    report("settle after a change", settles);
    report("rights check in memory", after);
    Ok(())
}

#[sqlx::test]
#[ignore = "benchmark"]
async fn kept_sign_in_benchmark(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let tokens = &stage.world.cloud.tokens;
    let (_, secret) = tokens.issue(stage.user, "phone").await?;
    for (label, secret) in [
        ("app password", secret.as_str()),
        ("password", "correct horse battery staple"),
    ] {
        let started = Instant::now();
        tokens.authenticate("ada", secret, "203.0.113.7").await?;
        println!("first sign-in with {label}: {:?}", started.elapsed());
        let mut kept = Vec::with_capacity(CHECKS);
        for _ in 0..CHECKS {
            let started = Instant::now();
            tokens.authenticate("ada", secret, "203.0.113.7").await?;
            kept.push(started.elapsed());
        }
        report(&format!("kept sign-in with {label}"), kept);
    }
    Ok(())
}

#[sqlx::test]
#[ignore = "benchmark"]
async fn many_connections_benchmark(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let connections: Vec<i64> = sqlx::query_scalar(
        "INSERT INTO app_tokens (user_id, name, token_hash, created_at)
         SELECT $1, 'phone ' || n, convert_to('hash ' || n, 'UTF8'), 0 FROM generate_series(1, 8000) AS n
         RETURNING id",
    )
    .bind(stage.user)
    .fetch_all(&db)
    .await?;
    let tokens = &stage.world.cloud.tokens;
    for count in [1, 100, 8_000] {
        let mut asked = Vec::with_capacity(SETTLES);
        for _ in 0..SETTLES {
            let started = Instant::now();
            let withdrawn = tokens.withdrawn_app_tokens(&connections[..count]).await?;
            asked.push(started.elapsed());
            assert!(withdrawn.is_empty());
        }
        report(&format!("{count} connections, one statement"), asked);
    }
    Ok(())
}
