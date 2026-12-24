use std::time::{Duration, Instant};

use acloud_runtime::{ServiceLimits, ServiceState};
use tokio::net::TcpStream;

use super::{
    guest,
    house::{House, PATIENCE},
};

#[tokio::test(flavor = "multi_thread")]
async fn an_update_keeps_the_port_open_and_closes_old_connections_bit_by_bit() {
    let house = House::open(ServiceLimits::default()).await;
    let mut old = house.enter().await;
    let mut later = house.enter().await;
    let update = house.replace(guest::part(), Duration::from_secs(2));
    let visit = async {
        assert!(old.is_closed_within(Duration::from_millis(1_600)).await);
        assert_eq!(later.ask("echo until the end").await, "until the end");
        assert_eq!(
            later.ask("step upper milk").await,
            "refused this part is ending"
        );
        let mut new = house.enter().await;
        assert_eq!(new.ask("step upper milk").await, "step MILK");
        assert!(later.is_closed_within(PATIENCE).await);
        new
    };
    let (updated, mut new) = tokio::join!(update, visit);
    updated.unwrap();
    assert_eq!(new.ask("echo stays").await, "stays");
    assert_eq!(house.service.load().connections, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_does_not_begin_leaves_the_old_part_running() {
    let broken = guest::broken_part();
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    let refused = house.replace(broken, Duration::ZERO).await;
    assert!(refused.is_err());
    assert_eq!(client.ask("echo still").await, "still");
    assert_eq!(house.enter().await.ask("echo new").await, "new");
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_closes_every_connection_and_the_port() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    let address = house.service.addresses()[0];
    house.service.stop().await;
    assert!(client.is_closed_within(PATIENCE).await);
    assert_eq!(house.service.state(), ServiceState::Stopped);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(TcpStream::connect(address).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_stops_lets_work_in_progress_finish() {
    let house = House::open(ServiceLimits::default()).await;
    let mut idle = house.enter().await;
    let mut busy = house.enter().await;
    busy.say("step slow kept").await;
    assert_eq!(busy.ask("echo sent").await, "sent");
    let began = Instant::now();

    let visit = async {
        assert!(idle.is_closed_within(Duration::from_millis(200)).await);
        assert_eq!(busy.hear().await, "step kept");
        assert!(busy.is_closed_within(PATIENCE).await);
    };
    tokio::join!(house.service.finish(PATIENCE), visit);

    assert!(began.elapsed() < Duration::from_secs(5));
    assert_eq!(house.service.state(), ServiceState::Stopped);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_does_not_leave_is_cut_when_the_time_is_up() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    assert_eq!(client.ask("stay").await, "staying");
    let began = Instant::now();

    house.service.finish(Duration::from_millis(300)).await;

    assert!(client.is_closed_within(PATIENCE).await);
    assert!(began.elapsed() >= Duration::from_millis(300));
}
