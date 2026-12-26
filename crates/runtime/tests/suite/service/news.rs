use acloud_runtime::ServiceLimits;

use super::house::House;

#[tokio::test(flavor = "multi_thread")]
async fn news_reach_only_the_connections_that_listen() {
    let house = House::open(ServiceLimits::default()).await;
    let mut milk = house.enter().await;
    let mut bread = house.enter().await;
    assert_eq!(milk.ask("listen milk").await, "listening");
    assert_eq!(bread.ask("listen bread").await, "listening");
    house.service.tell("milk", "is sour");
    house.service.tell("bread", "is fresh");
    assert_eq!(milk.hear().await, "told milk is sour");
    assert_eq!(bread.hear().await, "told bread is fresh");
}

#[tokio::test(flavor = "multi_thread")]
async fn news_nobody_takes_are_dropped_and_reported_once() {
    let house = House::open(ServiceLimits {
        max_news_waiting: 2,
        ..ServiceLimits::default()
    })
    .await;
    let mut listener = house.enter().await;
    let mut busy = house.enter().await;
    assert_eq!(listener.ask("listen milk").await, "listening");
    busy.say("rest 600").await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    for number in 0..5 {
        house.service.tell("milk", &number.to_string());
    }
    assert_eq!(listener.hear().await, "told milk 0");
    assert_eq!(listener.hear().await, "told milk 1");
    assert_eq!(listener.hear().await, "missed");
    assert_eq!(listener.ask("echo quiet").await, "quiet");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_line_to_the_other_servers_is_told_to_listeners() {
    let house = House::open(ServiceLimits::default()).await;
    let mut listener = house.enter().await;
    let mut other = house.enter().await;
    assert_eq!(listener.ask("listen milk").await, "listening");
    house.service.missed();
    assert_eq!(listener.hear().await, "missed");
    assert_eq!(other.ask("echo nothing").await, "nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_listens_to_a_limited_number_of_names() {
    let house = House::open(ServiceLimits {
        max_names_per_connection: 1,
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;
    assert_eq!(client.ask("listen milk").await, "listening");
    assert_eq!(client.ask("listen milk").await, "listening");
    assert_eq!(client.ask("listen bread").await, "too many");
}
