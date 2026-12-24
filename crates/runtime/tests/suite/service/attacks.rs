use std::time::Duration;

use acloud_runtime::{Limits, ServiceLimits, ServiceState};

use super::{
    guest,
    house::{House, PATIENCE},
};
use crate::world::World;

const SOON: Duration = Duration::from_secs(3);
const LOOK: Duration = Duration::from_millis(20);

fn asked(house: &House, what: &str) -> usize {
    let asked = house.host.asked.lock().unwrap();
    asked.iter().filter(|one| *one == what).count()
}

async fn until_asked(house: &House, what: &str) {
    let found = async {
        while asked(house, what) == 0 {
            tokio::time::sleep(LOOK).await;
        }
    };
    tokio::time::timeout(PATIENCE, found).await.unwrap();
}

async fn until_empty(house: &House) {
    until_left(house, 0).await;
}

async fn until_left(house: &House, connections: usize) {
    let left = async {
        while house.service.load().connections > connections {
            tokio::time::sleep(LOOK).await;
        }
    };
    tokio::time::timeout(PATIENCE, left).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_asks_without_end_is_stopped() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;

    client.say("flood").await;

    let state = house
        .until(|state| matches!(state, ServiceState::Pausing { .. }))
        .await;
    let ServiceState::Pausing { reason, .. } = state else {
        unreachable!()
    };
    assert!(reason.contains("asked for more than it takes"), "{reason}");
    assert_eq!(house.enter().await.ask("echo back").await, "back");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_with_a_long_name_or_a_large_input_never_reaches_the_server() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;

    for command in ["wide 201", "wide 1000000", "heavy 1048577"] {
        let answer = client.ask(command).await;
        assert_eq!(answer, "refused this step is too large", "{command}");
    }

    assert!(house.host.asked.lock().unwrap().is_empty());
    assert_eq!(client.ask("step upper on").await, "step ON");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_so_many_passwords_wait_and_none_for_a_client_that_left() {
    let house = House::open(ServiceLimits {
        max_sign_ins_running: 1,
        max_sign_ins_waiting: 2,
        ..ServiceLimits::default()
    })
    .await;
    let mut anna = house.enter_encrypted().await;
    let mut gone = house.enter_encrypted().await;
    let mut late = house.enter_encrypted().await;
    let held = house.host.sign_ins.acquire_many(100).await.unwrap();
    anna.say("login anna right").await;
    until_asked(&house, "login anna").await;
    gone.say("login gone right").await;
    assert_eq!(gone.ask("echo sent").await, "sent");

    assert_eq!(late.ask("login late right").await, "you are nobody");

    drop(gone);
    tokio::time::sleep(LOOK * 10).await;
    drop(held);
    assert_eq!(anna.hear().await, "you are anna");
    assert_eq!(late.ask("login late right").await, "you are late");
    assert_eq!(asked(&house, "login gone"), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_password_is_refused_without_asking() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter_encrypted().await;

    let long = "x".repeat(2_000);

    let wrong = client.ask(&format!("login anna {long}")).await;
    assert_eq!(wrong, "you are nobody");
    assert_eq!(
        client.ask(&format!("login {long} right")).await,
        "you are nobody"
    );
    assert!(house.host.asked.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stranger_that_keeps_talking_is_closed_in_the_end() {
    let house = House::open(ServiceLimits {
        introduction: Duration::from_millis(1_000),
        ..ServiceLimits::default()
    })
    .await;
    let mut known = house.enter().await;
    assert_eq!(known.ask("identified").await, "known");
    let mut stranger = house.enter().await;

    let talk = async {
        while stranger.still_answers("echo on").await {
            tokio::time::sleep(LOOK).await;
        }
    };

    tokio::time::timeout(SOON, talk).await.unwrap();
    assert_eq!(known.ask("echo still").await, "still");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_step_of_a_closed_connection_does_not_run() {
    let house = House::open(ServiceLimits {
        max_steps_running: 1,
        ..ServiceLimits::default()
    })
    .await;
    let mut other = house.enter().await;
    let mut anna = house.enter_encrypted().await;
    anna.ask("login anna right").await;
    other.say("step slow on").await;
    until_asked(&house, "slow").await;
    anna.say("mine who").await;
    assert_eq!(anna.ask("echo sent").await, "sent");

    drop(anna);

    assert_eq!(other.hear().await, "step on");
    assert_eq!(other.ask("step upper on").await, "step ON");
    assert_eq!(asked(&house, "who"), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn all_parts_together_hold_only_so_many_connections() {
    let world = World::new(Limits {
        max_part_connections: 1,
        ..Limits::default()
    })
    .await;
    let house = House::within(world, guest::part(), ServiceLimits::default()).await;
    let first = house.enter().await;

    let refused = house.dial().await;

    let mut refused = super::house::Client::new(refused);
    assert!(refused.is_closed_within(SOON).await);
    drop(first);
    until_empty(&house).await;
    house.enter().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn all_parts_together_run_only_so_many_steps_at_a_time() {
    let world = World::new(Limits {
        max_part_steps: 1,
        ..Limits::default()
    })
    .await;
    let house = House::within(world, guest::part(), ServiceLimits::default()).await;
    let mut one = house.enter().await;
    let mut other = house.enter().await;
    one.say("step slow on").await;
    until_asked(&house, "slow").await;

    other.say("step upper on").await;
    assert_eq!(other.ask("echo sent").await, "sent");

    assert_eq!(asked(&house, "upper"), 0);
    assert_eq!(one.hear().await, "step on");
    assert_eq!(other.hear().await, "step ON");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_address_does_not_fill_the_queue_of_passwords() {
    let house = House::open(ServiceLimits {
        max_sign_ins_per_address: 1,
        ..ServiceLimits::default()
    })
    .await;
    let mut anna = house.enter_encrypted().await;
    let mut late = house.enter_encrypted().await;
    let held = house.host.sign_ins.acquire_many(100).await.unwrap();
    anna.say("login anna right").await;
    until_asked(&house, "login anna").await;

    assert_eq!(late.ask("login late right").await, "you are nobody");

    drop(held);
    assert_eq!(anna.hear().await, "you are anna");
    assert_eq!(late.ask("login late right").await, "you are late");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_connection_gives_its_place_in_the_queue_of_passwords_back_only_when_done() {
    let house = House::open(ServiceLimits {
        max_sign_ins_per_address: 1,
        ..ServiceLimits::default()
    })
    .await;
    let mut anna = house.enter_encrypted().await;
    let mut late = house.enter_encrypted().await;
    let held = house.host.sign_ins.acquire_many(100).await.unwrap();
    anna.say("login anna right").await;
    until_asked(&house, "login anna").await;

    drop(anna);
    until_left(&house, 1).await;

    assert_eq!(late.ask("login late right").await, "you are nobody");
    drop(held);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_that_waits_for_other_parts_does_not_run_once_its_connection_is_closed() {
    let world = World::new(Limits {
        max_part_steps: 1,
        ..Limits::default()
    })
    .await;
    let house = House::within(world, guest::part(), ServiceLimits::default()).await;
    let mut other = house.enter().await;
    let mut anna = house.enter_encrypted().await;
    anna.ask("login anna right").await;
    other.say("step slow on").await;
    until_asked(&house, "slow").await;
    anna.say("mine who").await;
    assert_eq!(anna.ask("echo sent").await, "sent");

    drop(anna);

    assert_eq!(other.hear().await, "step on");
    assert_eq!(other.ask("step upper on").await, "step ON");
    assert_eq!(asked(&house, "who"), 0);
}
