use std::collections::BTreeSet;
use std::sync::Arc;

use acloud_apps::pools::{place, set_pool};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::servers::{Duty, Line, Part, Work};
use acloud_core::testing::aging::{age_servers, age_signs};
use acloud_core::testing::committed;
use sqlx::PgPool;

use crate::common::*;

const ALL: [Work; 4] = [Work::Apps, Work::Letters, Work::Search, Work::Storage];
const ALONE: Part = Part::Shared { servers: 1 };

fn line(pool: &str, work: &[Work]) -> Line {
    Line {
        version: "0.8.5".to_owned(),
        zone: None,
        store: "s3:all/".to_owned(),
        connections: 5,
        pool: pool.to_owned(),
        work: work.iter().copied().collect::<BTreeSet<_>>(),
    }
}

async fn in_a_pool(cloud: &Cloud, app: &str, pool: &str) {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
        VALUES ($1, '1.0.0', 'component', '{}', 0, 0)",
    )
    .bind(app)
    .execute(&cloud.db)
    .await
    .unwrap();
    committed(cloud, async |tx| {
        let by = By::System("test");
        set_pool(tx, pool, 1, &by).await?;
        place(tx, app, Some(pool), &by).await
    })
    .await
    .unwrap();
}

async fn duty(cloud: &Cloud) -> Arc<Duty> {
    cloud.servers.stay().await.unwrap();
    cloud.servers.duty()
}

async fn passes(db: &PgPool, seconds: i64) {
    age_servers(db, seconds).await.unwrap();
    age_signs(db, seconds).await.unwrap();
}

#[sqlx::test]
async fn a_pool_does_its_own_work_until_it_is_silent_and_again_when_it_returns(db: PgPool) {
    let (general, own) = (world(db.clone()), world(db.clone()));
    let (general, own) = (&general.cloud, &own.cloud);
    in_a_pool(general, "chat", "talk").await;
    general.servers.join(line("", &ALL)).await.unwrap();
    assert_eq!(general.servers.duty().of("chat"), ALONE);

    own.servers.join(line("talk", &ALL)).await.unwrap();
    assert_eq!(own.servers.duty().of("chat"), Part::Whole { apps: 1 });
    assert_eq!(own.servers.duty().of("mail"), Part::Leaves);
    assert_eq!(duty(general).await.of("chat"), Part::Helps);
    assert_eq!(duty(general).await.of("mail"), ALONE);

    passes(&db, 25).await;
    assert_eq!(duty(general).await.of("chat"), Part::Helps);
    passes(&db, 10).await;
    assert_eq!(duty(general).await.of("chat"), ALONE);

    duty(own).await;
    assert_eq!(duty(general).await.of("chat"), Part::Helps);
}

#[sqlx::test]
async fn servers_of_pools_do_everything_only_when_no_general_server_lives(db: PgPool) {
    let (general, own) = (world(db.clone()), world(db.clone()));
    let (general, own) = (&general.cloud, &own.cloud);
    in_a_pool(general, "chat", "talk").await;
    in_a_pool(general, "forms", "slow").await;
    general.servers.join(line("", &ALL)).await.unwrap();
    own.servers.join(line("talk", &ALL)).await.unwrap();
    for work in ALL {
        assert!(!own.servers.duty().does(work), "{work:?}");
        assert!(general.servers.duty().does(work), "{work:?}");
    }

    general.servers.leave().await.unwrap();
    assert!(
        !duty(own).await.does(Work::Search),
        "a short restart moves nothing"
    );
    passes(&db, 31).await;

    let alone = duty(own).await;
    assert!(ALL.iter().all(|work| alone.does(*work)));
    assert_eq!(alone.of("mail"), ALONE);
    assert_eq!(alone.of("forms"), ALONE);
    assert_eq!(alone.of("chat"), Part::Whole { apps: 1 });
}

#[sqlx::test]
async fn work_that_no_general_server_does_stays_with_the_pool(db: PgPool) {
    let (general, own) = (world(db.clone()), world(db));
    let only_files = [Work::Apps, Work::Storage];
    general
        .cloud
        .servers
        .join(line("", &only_files))
        .await
        .unwrap();
    own.cloud.servers.join(line("talk", &ALL)).await.unwrap();

    let duty = own.cloud.servers.duty();

    let done: Vec<Work> = ALL.into_iter().filter(|work| duty.does(*work)).collect();
    assert_eq!(done, [Work::Letters, Work::Search]);
}

#[sqlx::test]
async fn a_server_of_an_unknown_pool_leaves_all_work_and_learns_of_its_pool(db: PgPool) {
    let (general, lost) = (world(db.clone()), world(db));
    let (general, lost) = (&general.cloud, &lost.cloud);
    in_a_pool(general, "chat", "talk").await;
    general.servers.join(line("", &ALL)).await.unwrap();
    lost.servers.join(line("tlak", &ALL)).await.unwrap();

    let none = lost.servers.duty();
    assert!(none.is_unknown());
    assert!(ALL.iter().all(|work| !none.does(*work)));
    assert_eq!(none.of("chat"), Part::Leaves);
    assert_eq!(duty(general).await.of("chat"), ALONE);

    in_a_pool(general, "forms", "tlak").await;
    assert_eq!(duty(lost).await.of("forms"), Part::Whole { apps: 1 });
    assert_eq!(duty(general).await.of("forms"), Part::Helps);
}

#[sqlx::test]
async fn a_clock_that_was_set_back_keeps_no_dead_pool_alive(db: PgPool) {
    let (general, own) = (world(db.clone()), world(db.clone()));
    let (general, own) = (&general.cloud, &own.cloud);
    in_a_pool(general, "chat", "talk").await;
    general.servers.join(line("", &ALL)).await.unwrap();
    own.servers.join(line("talk", &ALL)).await.unwrap();

    passes(&db, -3600).await;

    assert_eq!(duty(general).await.of("chat"), ALONE);
    duty(own).await;
    assert_eq!(duty(general).await.of("chat"), Part::Helps);
}

#[sqlx::test]
async fn limits_follow_the_servers_that_work_for_an_app(db: PgPool) {
    let worlds: Vec<_> = (0..4).map(|_| world(db.clone())).collect();
    let [own, general @ ..] = worlds.as_slice() else {
        panic!("four servers");
    };
    in_a_pool(&own.cloud, "chat", "talk").await;
    for one in general {
        one.cloud.servers.join(line("", &ALL)).await.unwrap();
    }
    own.cloud.servers.join(line("talk", &ALL)).await.unwrap();
    let (own, general) = (&own.cloud, &general[0].cloud);
    let duties = (duty(own).await, duty(general).await);
    let signed = [own, general].map(|one| one.servers.share_of(600));
    assert_eq!(signed, [150, 150]);
    let (own, general) = duties;

    assert_eq!([own.of("chat").jobs(), general.of("chat").jobs()], [16, 1]);
    assert_eq!([own.of("mail").jobs(), general.of("mail").jobs()], [0, 2]);
    assert_eq!([own.logins("chat"), general.logins("chat")], [8, 4]);
    assert_eq!(own.logins("mail"), 4);
}

fn opens(cloud: &Cloud, parts: &[&str]) {
    let parts = parts.iter().map(ToString::to_string);
    cloud.servers.has_open(parts.collect());
}

#[sqlx::test]
async fn a_general_server_holds_a_port_until_the_pool_has_it_open(db: PgPool) {
    let (general, own) = (world(db.clone()), world(db.clone()));
    let (general, own) = (&general.cloud, &own.cloud);
    in_a_pool(general, "chat", "talk").await;
    general.servers.join(line("", &ALL)).await.unwrap();
    own.servers.join(line("talk", &ALL)).await.unwrap();
    assert!(duty(general).await.holds_ports_of("chat"), "not open yet");
    assert!(own.servers.duty().holds_ports_of("chat"));
    assert!(!own.servers.duty().holds_ports_of("mail"));

    opens(own, &["chat", "mail", "gone"]);
    duty(own).await;
    assert!(!duty(general).await.holds_ports_of("chat"));
    assert!(duty(general).await.holds_ports_of("mail"));

    opens(own, &[]);
    passes(&db, 25).await;
    duty(own).await;
    assert!(!duty(general).await.holds_ports_of("chat"));
    passes(&db, 10).await;
    duty(own).await;
    assert!(duty(general).await.holds_ports_of("chat"));
}

#[sqlx::test]
async fn connections_are_divided_by_the_servers_that_hold_the_port(db: PgPool) {
    let worlds: Vec<_> = (0..4).map(|_| world(db.clone())).collect();
    let [own, general @ ..] = worlds.as_slice() else {
        panic!("four servers");
    };
    in_a_pool(&own.cloud, "chat", "talk").await;
    for one in general {
        one.cloud.servers.join(line("", &ALL)).await.unwrap();
    }
    own.cloud.servers.join(line("talk", &ALL)).await.unwrap();

    let (own, general) = (duty(&own.cloud).await, duty(&general[0].cloud).await);

    assert_eq!(own.holders_of_ports("chat"), 1);
    assert_eq!(general.holders_of_ports("chat"), 4);
    assert_eq!(general.holders_of_ports("mail"), 3);
}

#[sqlx::test]
async fn without_a_general_server_another_pool_holds_a_port_its_own_cannot_open(db: PgPool) {
    let (own, other) = (world(db.clone()), world(db.clone()));
    let (own, other) = (&own.cloud, &other.cloud);
    in_a_pool(own, "chat", "talk").await;
    in_a_pool(own, "mail", "post").await;
    own.servers.join(line("talk", &ALL)).await.unwrap();
    other.servers.join(line("post", &ALL)).await.unwrap();

    assert!(duty(other).await.holds_ports_of("chat"), "nobody has it");
    assert_eq!(other.servers.duty().of("chat"), Part::Leaves);

    opens(own, &["chat"]);
    duty(own).await;
    assert!(!duty(other).await.holds_ports_of("chat"));
}
