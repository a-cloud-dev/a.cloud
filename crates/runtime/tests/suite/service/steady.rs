use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use acloud_runtime::{ServiceLimits, ServiceState};

use super::house::{House, PATIENCE};

async fn knocks_without_end() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("knock").await;
    let begun = Instant::now();
    let mut beats = 0;
    while begun.elapsed() < Duration::from_secs(2) {
        tokio::time::sleep(Duration::from_millis(10)).await;
        beats += 1;
    }
    assert!(
        beats > 50,
        "the only thread came free {beats} times in two seconds"
    );
    assert_eq!(house.service.state(), ServiceState::Running);
    client.say("echo busy").await;
    let answer = tokio::time::timeout(Duration::from_millis(500), client.hear()).await;
    assert!(answer.is_err(), "the part does not knock: {answer:?}");
    assert!(house.service.load().connections > 0);
    tokio::time::timeout(PATIENCE, house.service.stop())
        .await
        .expect("the part cannot be ended");
}

#[test]
fn a_part_that_is_always_answered_at_once_shares_the_only_thread() {
    let (done, waiting) = mpsc::channel();
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(knocks_without_end());
        done.send(()).unwrap();
    });
    let ended = waiting.recv_timeout(Duration::from_secs(90));
    assert!(ended.is_ok(), "the part holds the only thread");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_may_only_compute_so_much_in_a_span_of_time() {
    let house = House::open(ServiceLimits {
        computing: Duration::from_millis(2),
        computing_span: Duration::from_millis(400),
        event_time: Duration::from_secs(120),
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;
    let begun = std::time::Instant::now();
    assert_eq!(client.ask("crunch 100000000").await, "crunched");
    assert!(
        begun.elapsed() >= Duration::from_secs(1),
        "{:?}",
        begun.elapsed()
    );
}
