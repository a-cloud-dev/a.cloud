use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use acloud_runtime::{ServiceLimits, ServiceState};

use super::{
    guest,
    house::{House, PATIENCE},
};

fn short() -> ServiceLimits {
    ServiceLimits {
        event_time: Duration::from_millis(500),
        first_pause: Duration::from_millis(300),
        ..ServiceLimits::default()
    }
}

async fn ends_and_returns(command: &str, reason: &str, limits: ServiceLimits) {
    let house = House::open(limits).await;
    let mut client = house.enter().await;
    client.say(command).await;
    let state = house
        .until(|state| !matches!(state, ServiceState::Running))
        .await;
    let ServiceState::Pausing { reason: found, .. } = state else {
        panic!("{command} leaves the part {state:?}");
    };
    assert!(found.contains(reason), "{found}");
    assert!(client.is_closed_within(PATIENCE).await);
    assert_eq!(house.enter().await.ask("echo back").await, "back");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endless_loop_is_noticed_and_the_part_starts_again() {
    let limits = ServiceLimits {
        event_time: Duration::from_secs(3_600),
        ..short()
    };
    ends_and_returns("loop", "did not finish handling an event in time", limits).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_only_sleeps_is_noticed_too() {
    ends_and_returns(
        "rest 3600000",
        "did not finish handling an event in time",
        short(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_takes_a_breath_may_work_on_longer_than_one_event() {
    let limits = ServiceLimits {
        event_time: Duration::from_millis(500),
        event_fuel: 8_000_000,
        ..short()
    };
    let house = House::open(limits).await;
    let mut client = house.enter().await;

    assert_eq!(client.ask("long-work 20").await, "worked");

    assert!(matches!(house.service.state(), ServiceState::Running));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_breathes_before_it_ever_waits_is_noticed() {
    let house = House::of(guest::breathing_part(), short()).await;

    let state = house
        .until(|state| matches!(state, ServiceState::Pausing { .. }))
        .await;

    let ServiceState::Pausing { reason, .. } = state else {
        panic!("{state:?}");
    };
    assert!(reason.contains("in time"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_only_breathes_is_refused() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;

    assert_eq!(client.ask("echo before").await, "before");

    let update = house.replace(guest::breathing_part(), Duration::ZERO);
    let refused = tokio::time::timeout(PATIENCE * 3, update).await;

    assert!(matches!(refused, Ok(Err(_))), "{refused:?}");
    assert_eq!(client.ask("echo still").await, "still");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_stops_while_such_an_update_is_tried() {
    let house = House::open(ServiceLimits::default()).await;

    let stop = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        house.service.stop().await;
    };
    house.prepare_next(guest::breathing_part()).await;
    let update = house.replace_prepared(Duration::ZERO);
    let ended = tokio::time::timeout(Duration::from_secs(8), async { tokio::join!(update, stop) });

    let ended = ended.await;
    assert!(matches!(ended, Ok((Err(_), ()))), "{ended:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_takes_all_memory_ends_alone() {
    ends_and_returns("eat", "used too much memory", short()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crash_ends_the_connections_and_the_part_starts_again() {
    ends_and_returns("die", "", short()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn pauses_grow_and_the_part_stays_off_in_the_end() {
    let limits = ServiceLimits {
        first_pause: Duration::from_millis(100),
        max_failures: 4,
        ..short()
    };
    let begun = Instant::now();
    let house = House::of(guest::broken_part(), limits).await;
    let state = house
        .until(|state| matches!(state, ServiceState::Off { .. }))
        .await;
    assert!(matches!(state, ServiceState::Off { reason } if !reason.is_empty()));
    assert!(begun.elapsed() >= Duration::from_millis(100 + 200 + 400));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(matches!(house.service.state(), ServiceState::Off { .. }));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_turned_away_while_it_opens_is_denied() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("connect out slow.test 25").await;
    tokio::time::timeout(PATIENCE, async {
        while house.host.on_the_way.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    house.review().await;

    assert_eq!(client.hear().await, "not opened Failure::Denied");
}
