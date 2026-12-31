use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use acloud_runtime::{Limits, Service, ServiceLimits, ServiceState};
use tokio::io::AsyncWriteExt;

use super::{
    guest,
    house::{Client, House, PATIENCE},
};
use crate::world::World;

const KIB: usize = 1024;

#[tokio::test(flavor = "multi_thread")]
async fn a_part_holds_only_so_many_connections() {
    let house = House::open(ServiceLimits {
        max_connections: 2,
        ..ServiceLimits::default()
    })
    .await;
    let mut first = house.enter().await;
    let _second = house.enter().await;
    let mut third = Client::new(house.dial().await);
    assert!(third.is_closed_within(PATIENCE).await);
    first.say("bye").await;
    assert!(first.is_closed_within(PATIENCE).await);
    until_connections(&house, 1).await;
    house.enter().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_holds_few_connections_until_they_say_who_they_are() {
    let house = House::open(ServiceLimits {
        max_unidentified_per_address: 2,
        ..ServiceLimits::default()
    })
    .await;
    let mut anna = house.enter_encrypted().await;
    assert_eq!(anna.ask("login anna right").await, "you are anna");
    let mut first = house.enter().await;
    let _second = house.enter().await;
    let mut refused = Client::new(house.dial().await);
    assert!(refused.is_closed_within(PATIENCE).await);
    assert_eq!(first.ask("identified").await, "known");
    house.enter().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn silence_closes_a_connection() {
    let house = House::open(ServiceLimits {
        first_data: Duration::from_millis(300),
        quiet: Duration::from_millis(1_500),
        ..ServiceLimits::default()
    })
    .await;
    let mut silent = house.enter().await;
    let mut talking = house.enter().await;
    assert_eq!(talking.ask("echo here").await, "here");
    assert!(silent.is_closed_within(Duration::from_millis(1_200)).await);
    assert!(talking.is_closed_within(PATIENCE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_encryption_that_never_begins_closes_the_connection() {
    let house = House::open(ServiceLimits {
        handshake: Duration::from_millis(300),
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;
    assert_eq!(client.ask("secure").await, "go");
    assert!(client.is_closed_within(PATIENCE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_holds_only_so_many_waiting_bytes() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("push 65536").await;
    client.take(64 * KIB).await;
    client.say("push 65537").await;
    assert!(client.is_closed_within(PATIENCE).await);
    assert_eq!(house.service.state(), ServiceState::Running);
    assert_eq!(house.enter().await.ask("echo others").await, "others");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_holds_only_so_many_waiting_bytes() {
    let house = House::open(ServiceLimits {
        max_line_out_bytes: 8 * KIB * KIB,
        max_part_held_bytes: 900 * KIB,
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;
    client.say("push 921601").await;
    assert!(client.is_closed_within(PATIENCE).await);
    assert_eq!(house.enter().await.ask("echo others").await, "others");
}

fn wide_open(write: Duration) -> ServiceLimits {
    ServiceLimits {
        max_line_out_bytes: 64 * KIB * KIB,
        max_part_held_bytes: 64 * KIB * KIB,
        write,
        ..ServiceLimits::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_takes_nothing_is_closed() {
    let house = House::open(wide_open(Duration::from_millis(300))).await;
    let mut client = house.enter().await;
    client.say("push 16000000").await;
    until_connections(&house, 0).await;
    assert_eq!(house.service.load().waiting_out, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_cannot_pile_up_small_pieces_for_one_client() {
    let house = House::open(wide_open(Duration::from_secs(3_600))).await;
    let mut client = house.enter().await;
    client.say("pushes 40000").await;
    until_connections(&house, 0).await;
    assert_eq!(house.enter().await.ask("echo others").await, "others");
}

#[tokio::test(flavor = "multi_thread")]
async fn data_the_part_has_not_taken_is_bounded() {
    let house = House::open(ServiceLimits {
        max_part_in_bytes: 8 * KIB,
        ..ServiceLimits::default()
    })
    .await;
    let mut others = Vec::new();
    for _ in 0..6 {
        others.push(house.enter().await);
    }
    let mut busy = house.enter().await;
    busy.send(b"echo now\nrest 3000\n").await;
    assert_eq!(busy.hear().await, "now");
    for client in &mut others {
        client.send(&vec![b'a'; 8 * KIB]).await;
    }
    let filled = async {
        while house.service.load().waiting_in == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(PATIENCE, filled).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let waiting = house.service.load().waiting_in;
    assert!(waiting <= 8 * KIB, "{waiting}");
    assert_eq!(busy.hear().await, "rested");
    for client in &mut others {
        assert_eq!(client.ask("").await, "what?");
        assert_eq!(client.ask("echo on").await, "on");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn steps_run_a_few_at_a_time_and_only_so_many_wait() {
    let house = House::open(ServiceLimits {
        max_steps_running: 1,
        max_steps_waiting: 3,
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;
    let begun = std::time::Instant::now();
    client.send(&b"step slow a\n".repeat(4)).await;
    assert_eq!(
        client.hear().await,
        "refused too many steps are waiting",
        "the fourth is refused at once"
    );
    for _ in 0..3 {
        assert_eq!(client.hear().await, "step a");
    }
    assert!(begun.elapsed() >= Duration::from_millis(900));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_leaves_in_the_middle_leaves_nothing_behind() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("give 5000000").await;
    client.take(1_000).await;
    let mut stream = client.into_inner();
    let _gone = stream.shutdown().await;
    drop(stream);
    until_connections(&house, 0).await;
    let load = house.service.load();
    assert_eq!((load.waiting_in, load.waiting_out), (0, 0));
}

async fn until_connections(house: &House, wanted: usize) {
    let settled = tokio::time::timeout(PATIENCE, async {
        while house.service.load().connections != wanted {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    assert!(settled.await.is_ok(), "{:?}", house.service.load());
}

async fn until_stuck(house: &House) {
    let filled = tokio::time::timeout(PATIENCE, async {
        let mut waits = 0;
        while waits < 20 {
            tokio::time::sleep(Duration::from_millis(5)).await;
            let is_waiting = house.service.load().waiting_out > 0;
            waits = if is_waiting { waits + 1 } else { 0 };
        }
    });
    assert!(filled.await.is_ok(), "{:?}", house.service.load());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_does_not_read_leaves_room_for_the_others() {
    let house = House::open(ServiceLimits {
        max_part_held_bytes: 128 * KIB,
        ..ServiceLimits::default()
    })
    .await;
    let mut stuck = house.enter().await;
    stuck.say("give 50000000").await;
    until_stuck(&house).await;
    let mut greedy = house.enter().await;
    greedy.say("push 50000000").await;
    until_connections(&house, 1).await;

    let mut reader = house.enter().await;
    reader.say("give 2000000").await;

    assert_eq!(reader.take(2_000_000).await.len(), 2_000_000);
    until_stuck(&house).await;
    let waiting = house.service.load().waiting_out;
    assert!(waiting > 0 && waiting <= 64 * KIB, "{waiting}");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_part_too_many_says_why_it_waits_and_begins_when_another_ends() {
    let world = World::new(Limits {
        max_permanent_parts: 1,
        ..Limits::default()
    })
    .await;
    let limits = ServiceLimits {
        max_failures: 1,
        ..ServiceLimits::default()
    };
    let house = House::within(world, guest::part(), ServiceLimits::default()).await;
    settled(&house.service, |state| *state == ServiceState::Running).await;

    let late = house.one_more(limits).await.unwrap();

    let reason = "too many plugins with connections are running";
    let waits = |state: &ServiceState| matches!(state, ServiceState::Pausing { reason: said, .. } if said.contains(reason));
    settled(&late, waits).await;
    assert_eq!(house.enter().await.ask("echo same").await, "same");
    house.service.stop().await;
    settled(&late, |state| *state == ServiceState::Running).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_waits_while_the_memory_for_parts_is_used_and_says_so() {
    let world = World::new(Limits {
        max_part_memory_bytes: 2048 * KIB,
        ..Limits::default()
    })
    .await;
    let limits = ServiceLimits {
        max_failures: 1,
        ..ServiceLimits::default()
    };
    let house = House::within(world, guest::part(), ServiceLimits::default()).await;
    settled(&house.service, |state| *state == ServiceState::Running).await;

    let late = house.one_more(limits).await.unwrap();

    let reason = "use all the memory set aside for them";
    let waits = |state: &ServiceState| matches!(state, ServiceState::Pausing { reason: said, .. } if said.contains(reason));
    settled(&late, waits).await;
    assert_eq!(house.enter().await.ask("echo same").await, "same");
    house.service.stop().await;
    settled(&late, |state| *state == ServiceState::Running).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_finds_the_memory_of_all_apps_used_is_not_started_without_end() {
    let world = World::new(Limits {
        max_total_memory_bytes: 2048 * KIB,
        ..Limits::default()
    })
    .await;
    let limits = ServiceLimits {
        max_failures: 1,
        ..ServiceLimits::default()
    };
    let house = House::within(world, guest::part(), ServiceLimits::default()).await;
    settled(&house.service, |state| *state == ServiceState::Running).await;

    let late = house.one_more(limits).await.unwrap();

    settled(&late, |state| matches!(state, ServiceState::Off { .. })).await;
    assert_eq!(house.enter().await.ask("echo same").await, "same");
}

async fn settled(service: &Service, what: impl Fn(&ServiceState) -> bool) {
    let found = async {
        while !what(&service.state()) {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    let is_settled = tokio::time::timeout(PATIENCE, found).await.is_ok();
    assert!(is_settled, "{:?}", service.state());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_servers_share_what_an_address_may_hold() {
    let house = House::open(ServiceLimits {
        servers: Arc::new(AtomicUsize::new(2)),
        max_unidentified_per_address: 4,
        first_data: PATIENCE * 10,
        ..ServiceLimits::default()
    })
    .await;
    let _first = house.enter().await;
    let _second = house.enter().await;

    let mut refused = Client::new(house.dial().await);

    assert!(refused.is_closed_within(PATIENCE).await);
}
