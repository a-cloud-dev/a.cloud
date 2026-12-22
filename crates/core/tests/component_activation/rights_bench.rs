use std::time::{Duration, Instant};

use acloud_core::{
    access::{TargetKind, TrustContext, decide},
    plugins::Verdict,
};
use sqlx::PgPool;

use crate::rights::{Stage, leased, staged};
use crate::support::{SCOPE, STORE, TestResult};

const CHECKS: usize = 400;
const SETTLES: usize = 20;

async fn queried(stage: &Stage) -> TestResult<bool> {
    let cloud = &stage.world.cloud;
    let found = cloud
        .plugins
        .component_hop(SCOPE, 1, "middle", STORE)
        .await?
        .ok_or("no binding")?;
    let user = cloud.users.find(stage.user).await?;
    let snapshot = cloud.access.snapshot().await?;
    let zone = snapshot
        .zones
        .iter()
        .find(|zone| zone.id == stage.actor().zone)
        .ok_or("no zone")?;
    let trust = TrustContext {
        zone_id: zone.id.clone(),
        zone_label: zone.label.clone(),
        rank: zone.rank,
        bound_by_container: false,
    };
    let restricted = [TargetKind::App, TargetKind::Plugin]
        .into_iter()
        .any(|kind| {
            decide(&snapshot, &trust, kind, &found.provider)
                .restriction()
                .is_some()
        });
    let settings = cloud.instance.read().await?;
    Ok(!user.is_disabled && !restricted && !settings.disabled_apps.contains(&found.provider))
}

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let at = |percent: usize| samples[(samples.len() - 1) * percent / 100];
    println!("{label}: p50={:?} p99={:?}", at(50), at(99));
}

#[sqlx::test]
#[ignore = "benchmark"]
async fn rights_benchmark(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let mut before = Vec::with_capacity(CHECKS);
    for _ in 0..CHECKS {
        let started = Instant::now();
        assert!(queried(&stage).await?);
        before.push(started.elapsed());
    }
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
        stage.world.plugins.settle_rights().await?;
        settles.push(started.elapsed());
    }
    report("one statement", statements);
    report("settle after a change", settles);
    report("rights check with queries per hop", before);
    report("rights check in memory", after);
    Ok(())
}
