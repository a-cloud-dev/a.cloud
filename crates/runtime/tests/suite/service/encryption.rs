use std::time::Duration;

use acloud_runtime::ServiceLimits;
use tokio::net::TcpStream;

use super::house::{Client, House, PATIENCE};

#[tokio::test(flavor = "multi_thread")]
async fn a_secure_port_is_encrypted_from_the_first_byte() {
    let house = House::open(ServiceLimits::default()).await;
    house.enter().await;
    let plain = TcpStream::connect(house.service.addresses()[1])
        .await
        .unwrap();
    let mut client = house.encrypt(plain).await;
    assert_eq!(client.hear().await, "hello 127.0.0.1 on closed");
    assert_eq!(client.ask("echo hidden").await, "hidden");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_may_send_its_first_encrypted_bytes_at_once() {
    let house = House::open(ServiceLimits::default()).await;
    for _ in 0..50 {
        let mut client = house.enter().await;
        assert_eq!(client.ask("secret").await, "no");
        assert_eq!(client.ask("secure").await, "go");
        let mut client = house.encrypt(client.into_inner()).await;
        assert_eq!(client.ask("secret").await, "yes");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_switch_does_not_wait_for_a_busy_part() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    assert_eq!(client.ask("secure-and-rest 5000").await, "go");
    let begun = std::time::Instant::now();
    let mut client = house.encrypt(client.into_inner()).await;
    assert!(begun.elapsed().as_millis() < 4_900);
    assert_eq!(client.ask("secret").await, "yes");
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_sent_along_with_the_switch_are_thrown_away() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.send(b"secure\necho smuggled\nstep upper smug").await;
    assert_eq!(client.hear().await, "go");
    let mut client = house.encrypt(client.into_inner()).await;
    assert_eq!(client.ask("gled").await, "what?");
    assert_eq!(client.ask("secret").await, "yes");
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_the_server_read_before_the_switch_never_reach_the_part() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("receive-and-secure 3000").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    client.say("echo smuggled").await;
    assert_eq!(client.hear().await, "go");
    let mut client = house.encrypt(client.into_inner()).await;
    assert_eq!(client.ask("secret").await, "yes");
}

#[tokio::test(flavor = "multi_thread")]
async fn bytes_that_are_no_encryption_end_the_connection() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client: Client<TcpStream> = house.enter().await;
    assert_eq!(client.ask("secure").await, "go");
    client.send(b"echo plain again\n").await;
    assert!(client.is_closed_within(PATIENCE).await);
    assert_eq!(house.enter().await.ask("echo others").await, "others");
}
