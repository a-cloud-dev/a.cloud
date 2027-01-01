use acloud_base::Error;
use acloud_core::servers::Line;
use acloud_core::testing::aging::{a_server_gone_for, age_servers, steady_for};
use acloud_core::transfers::Transfers;
use sqlx::PgPool;
use std::collections::BTreeSet;

use crate::common::*;

fn line(store: &str) -> Line {
    Line {
        version: "0.8.5".to_owned(),
        zone: None,
        store: store.to_owned(),
        connections: 32,
        pool: String::new(),
        work: BTreeSet::new(),
    }
}

#[sqlx::test]
async fn servers_know_of_each_other_until_they_leave_or_fall_silent(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db.clone()));
    let (one, two) = (&one.cloud.servers, &two.cloud.servers);
    assert_eq!(one.join(line("s3:all/")).await.unwrap().servers, 1);
    assert_eq!(two.join(line("s3:all/")).await.unwrap().servers, 2);
    assert_eq!((one.stay().await.unwrap(), one.living()), (2, 2));

    age_servers(&db, 16).await.unwrap();
    assert_eq!(one.stay().await.unwrap(), 1);
    assert_eq!(two.stay().await.unwrap(), 2);

    age_servers(&db, 41).await.unwrap();
    one.stay().await.unwrap();
    assert!(
        one.gone().await.unwrap().is_empty(),
        "the database was away for all"
    );
    steady_for(&db, &one.name(), 16).await.unwrap();
    assert_eq!(one.gone().await.unwrap(), [two.name()]);
    two.stay().await.unwrap();
    assert!(one.gone().await.unwrap().is_empty());

    two.leave().await.unwrap();
    assert_eq!(two.stay().await.unwrap(), 2, "who left does not come back");
    assert_eq!(one.stay().await.unwrap(), 1);
}

#[sqlx::test]
async fn servers_share_the_downloads_of_one_person(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db));
    let servers = &one.cloud.servers;
    let transfers = Transfers::limited(4, 8).among(servers.clone());
    servers.join(line("s3:all/")).await.unwrap();
    let alone: Vec<_> = (0..5).map(|_| transfers.acquire(Some(1), "a")).collect();
    assert_eq!(alone.iter().filter(|got| got.is_ok()).count(), 4);
    drop(alone);

    two.cloud.servers.join(line("s3:all/")).await.unwrap();
    servers.stay().await.unwrap();

    let shared: Vec<_> = (0..5).map(|_| transfers.acquire(Some(1), "a")).collect();
    assert_eq!(shared.iter().filter(|got| got.is_ok()).count(), 2);
}

#[sqlx::test]
async fn exports_are_counted_over_all_servers(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db));
    for cloud in [&one.cloud, &two.cloud, &one.cloud] {
        cloud.profiles.allow_export(7).await.unwrap();
    }

    let fourth = two.cloud.profiles.allow_export(7).await;

    assert!(matches!(fourth, Err(Error::Throttled)));
}

#[sqlx::test]
async fn a_server_that_no_longer_fits_into_the_database_is_refused(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db));
    let accepted = one.cloud.accepted_connections().await.unwrap();
    let most = Line {
        connections: accepted - 10,
        ..line("s3:all/")
    };
    one.cloud.servers.join(most).await.unwrap();

    let refused = two.cloud.servers.join(line("s3:all/")).await;

    let reason = refused.unwrap_err().to_string();
    assert!(reason.contains("PG_MAX_CONNECTIONS"), "{reason}");
    assert_eq!(one.cloud.servers.stay().await.unwrap(), 1);
}

#[sqlx::test]
async fn a_second_server_with_its_own_disk_is_refused(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db.clone()));
    one.cloud.servers.join(line("local:one")).await.unwrap();

    let refused = two.cloud.servers.join(line("local:two")).await;

    let reason = refused.unwrap_err().to_string();
    assert!(reason.contains("BLOB_BACKEND=s3"), "{reason}");
    two.cloud.servers.join(line("local:one")).await.unwrap();
}

#[sqlx::test]
async fn a_server_may_move_its_files_once_the_old_one_is_gone(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db.clone()));
    one.cloud.servers.join(line("local:one")).await.unwrap();
    age_servers(&db, 16).await.unwrap();

    two.cloud.servers.join(line("s3:all/")).await.unwrap();
}

#[sqlx::test]
async fn a_server_shows_that_it_lives_while_all_its_connections_are_busy(db: PgPool) {
    let busy = one_connection(&db).await;
    let one = world(busy.clone());
    let servers = &one.cloud.servers;
    servers.join(line("s3:all/")).await.unwrap();
    age_servers(&db, 16).await.unwrap();
    let _held = busy.acquire().await.unwrap();

    servers.stay().await.unwrap();

    let two = world(db);
    let together = two.cloud.servers.join(line("s3:all/")).await.unwrap();
    assert_eq!(together.servers, 2);
}

#[sqlx::test]
async fn a_sign_of_life_goes_on_after_its_connection_was_cut(db: PgPool) {
    let one = world(db.clone());
    let servers = &one.cloud.servers;
    servers.join(line("s3:all/")).await.unwrap();
    servers.stay().await.unwrap();
    sqlx::query(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
         WHERE datname = current_database() AND pid <> pg_backend_pid()
             AND query LIKE '%cloud_servers%'",
    )
    .execute(&db)
    .await
    .unwrap();

    assert_eq!(servers.stay().await.unwrap(), 1);
}

#[sqlx::test]
async fn who_leaves_is_not_put_back_by_a_sign_of_life_under_way(db: PgPool) {
    let one = world(db.clone());
    let servers = &one.cloud.servers;
    for round in 0..60 {
        servers.join(line("s3:all/")).await.unwrap();
        let (own, other) = (servers.clone(), servers.clone());
        let staying = tokio::spawn(async move { own.stay().await });
        let leaving = tokio::spawn(async move { other.leave().await });
        staying.await.unwrap().unwrap();
        leaving.await.unwrap().unwrap();

        let left = servers.together().await.unwrap().servers;
        assert_eq!(left, 0, "round {round}");
    }
}

#[sqlx::test]
async fn a_line_from_the_future_stops_nobody_and_is_removed(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db.clone()));
    let accepted = one.cloud.accepted_connections().await.unwrap();
    let most = Line {
        connections: accepted - 10,
        ..line("local:one")
    };
    one.cloud.servers.join(most).await.unwrap();
    let dead = one.cloud.servers.name();
    age_servers(&db, -3600).await.unwrap();

    let two = &two.cloud.servers;
    assert_eq!(two.join(line("local:two")).await.unwrap().servers, 1);

    steady_for(&db, &two.name(), 16).await.unwrap();
    assert_eq!(two.gone().await.unwrap(), [dead]);
}

#[sqlx::test]
async fn a_running_server_goes_on_when_the_clock_was_set_back(db: PgPool) {
    let one = world(db.clone());
    let servers = &one.cloud.servers;
    servers.join(line("s3:all/")).await.unwrap();
    age_servers(&db, -3600).await.unwrap();

    servers.stay().await.unwrap();

    steady_for(&db, &servers.name(), 16).await.unwrap();
    a_server_gone_for(&db, "server-dead", 41).await.unwrap();
    assert_eq!(servers.gone().await.unwrap(), ["server-dead"]);
}
