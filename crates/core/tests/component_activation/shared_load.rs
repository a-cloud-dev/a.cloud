use std::time::{Duration, Instant};

use acloud_rights::{Actor, Call, Error, Rights, Verdict, Who};
use sqlx::{PgPool, Postgres, Transaction, postgres::PgPoolOptions};

use crate::platform_rights::{EVERY_WAY, Taken, ask, staged};
use crate::support::{SCOPE, TestResult};

const ROUNDS: usize = 16;
const MANY: u32 = 64;
const LOADS: u32 = 2;
const PATIENCE: Duration = Duration::from_secs(20);
const LOOK: Duration = Duration::from_millis(10);
const READING: &str = "SELECT count(*) FROM pg_stat_activity
    WHERE datname = current_database() AND wait_event_type = 'Lock'
      AND query LIKE '%FROM network_zones%'";

async fn unproven(db: &PgPool) -> TestResult<(Rights, PgPool)> {
    let own = PgPoolOptions::new()
        .max_connections(MANY)
        .connect_with((*db.connect_options()).clone())
        .await?;
    Ok((Rights::new(own.clone()), own))
}

async fn held_while_reading(db: &PgPool) -> TestResult<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query("LOCK TABLE network_zones IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await?;
    Ok(held)
}

async fn a_load_is_reading(db: &PgPool) -> TestResult {
    let started = Instant::now();
    while sqlx::query_scalar::<_, i64>(READING).fetch_one(db).await? == 0 {
        assert!(started.elapsed() < PATIENCE, "nobody reads");
        tokio::time::sleep(LOOK).await;
    }
    Ok(())
}

async fn entered(rights: &Rights, call: &Call, user: i64) -> TestResult<bool> {
    let actor = Actor {
        scope: SCOPE,
        generation: call.generation,
        who: Who::Person(Some(user)),
        zone: "vpn",
    };
    let verdict = rights.enter(&actor, "app", &call.digest).await?;
    Ok(matches!(verdict, Verdict::Allowed(())))
}

#[sqlx::test]
async fn everyone_who_asks_without_a_proof_needs_no_more_than_two_connections(
    db: PgPool,
) -> TestResult {
    let stage = staged(db.clone()).await?;
    let call = stage.call().await?;
    let (rights, own) = unproven(&db).await?;
    let held = held_while_reading(&db).await?;
    let asking: Vec<_> = (0..ROUNDS)
        .flat_map(|_| EVERY_WAY)
        .map(|what| {
            let (rights, call) = (rights.clone(), call.clone());
            tokio::spawn(async move { ask(&rights, &call, what).await })
        })
        .collect();
    let entering: Vec<_> = (0..ROUNDS)
        .map(|_| {
            let (rights, call, user) = (rights.clone(), call.clone(), stage.user);
            tokio::spawn(async move { entered(&rights, &call, user).await.is_ok_and(|may| may) })
        })
        .collect();
    a_load_is_reading(&db).await?;
    let everyone = u64::try_from(asking.len() + entering.len())?;
    while rights.database_checks() < everyone {
        tokio::time::sleep(LOOK).await;
    }

    held.rollback().await?;

    for answer in asking {
        answer.await??;
    }
    for may in entering {
        assert!(may.await?);
    }
    assert!(own.size() <= LOADS, "{} connections", own.size());
    Ok(())
}

#[sqlx::test]
async fn whoever_asks_after_a_withdrawal_gets_no_load_that_began_before_it(
    db: PgPool,
) -> TestResult {
    let stage = staged(db.clone()).await?;
    let call = stage.call().await?;
    let (rights, _own) = unproven(&db).await?;
    let held = held_while_reading(&db).await?;
    let ask_in_background = || {
        let (rights, call) = (rights.clone(), call.clone());
        tokio::spawn(async move { ask(&rights, &call, Taken::Grant).await })
    };
    let before = ask_in_background();
    a_load_is_reading(&db).await?;

    stage.take(Taken::Grant).await?;
    let after = ask_in_background();
    while rights.database_checks() < 2 {
        tokio::time::sleep(LOOK).await;
    }
    held.rollback().await?;

    before.await??;
    let after = after.await?;
    assert!(matches!(after, Err(Error::Denied)), "{after:?}");
    Ok(())
}
