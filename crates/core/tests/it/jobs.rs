use std::time::Duration;

use acloud_core::{
    Result,
    jobs::{Job, Jobs},
};
use sqlx::PgPool;
use tokio::{sync::oneshot, task::JoinHandle, time::timeout};

use crate::common::{one_connection, world};

async fn hold_the_sweep(jobs: &Jobs) -> JoinHandle<Result<Option<()>>> {
    let jobs = jobs.clone();
    let (started, has_started) = oneshot::channel();
    let holder = tokio::spawn(async move {
        jobs.exclusive(Job::StorageSweep, false, async || {
            let _ = started.send(());
            std::future::pending().await
        })
        .await
    });
    assert_eq!(has_started.await, Ok(()), "the sweep never started");
    holder
}

#[sqlx::test]
async fn a_job_runs_once_at_a_time(db: PgPool) {
    let w = world(db);
    let holder = hold_the_sweep(&w.cloud.jobs).await;

    let second = w
        .cloud
        .jobs
        .exclusive(Job::StorageSweep, false, async || Ok(1))
        .await
        .unwrap();
    let other_job = w
        .cloud
        .jobs
        .exclusive(Job::Migrations, false, async || Ok(2))
        .await
        .unwrap();

    assert_eq!(second, None);
    assert_eq!(other_job, Some(2));
    holder.abort();
}

#[sqlx::test]
async fn cancelling_the_work_releases_the_lock(db: PgPool) {
    let w = world(db);
    let holder = hold_the_sweep(&w.cloud.jobs).await;
    holder.abort();
    let _ = holder.await;

    let again = timeout(
        Duration::from_secs(30),
        w.cloud
            .jobs
            .exclusive(Job::StorageSweep, true, async || Ok(1)),
    )
    .await
    .expect("the lock is still held")
    .unwrap();

    assert_eq!(again, Some(1));
}

#[sqlx::test]
async fn a_job_works_with_a_single_connection(db: PgPool) {
    let cloud = world(one_connection(&db).await).cloud;

    let swept = cloud
        .jobs
        .exclusive(Job::StorageSweep, false, async || {
            cloud.files.sweep_blobs().await
        })
        .await;

    assert_eq!(swept.expect("a sweep"), Some(0));
}
