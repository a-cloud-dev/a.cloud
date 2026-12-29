mod admission;
mod answers;
mod attacks;
mod browsers;
mod chromium;
mod client;
mod encryption;
mod failures;
mod guest;
mod house;
mod limits;
mod news;
mod outward;
mod people;
mod places;
mod signing_in;
mod steady;
mod update;
mod work;

use acloud_runtime::ServiceLimits;
use house::House;

#[tokio::test(flavor = "multi_thread")]
async fn a_part_answers_a_connection_and_calls_steps() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    assert_eq!(client.ask("echo first").await, "first");
    assert_eq!(client.ask("step upper milk").await, "step MILK");
    assert_eq!(
        client.ask("step missing milk").await,
        "refused no step is called missing"
    );
    assert_eq!(client.ask("echo still here").await, "still here");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_sends_much_in_pieces_and_closes() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("give 3000000").await;
    let given = client.take(3_000_000).await;
    assert!(given.iter().all(|byte| *byte == b'y'));
    client.say("bye").await;
    assert!(client.is_closed_within(house::PATIENCE).await);
}
