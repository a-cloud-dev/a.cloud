use std::time::Duration;

use acloud_runtime::ServiceLimits;

use super::house::{House, PATIENCE};

const MOST: usize = 64;

#[tokio::test(flavor = "multi_thread")]
async fn work_without_a_visitor_hears_what_it_listens_to_and_is_no_connection() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("work").await;
    client.say("attend outbox").await;
    assert_eq!(client.ask("echo begun").await, "begun");

    house.service.tell("outbox", "letter");

    assert_eq!(client.hear().await, "work told letter");
    assert_eq!(house.service.load().connections, 1);
    house.service.review().await.unwrap();
    house.service.tell("outbox", "another");
    assert_eq!(client.hear().await, "work told another");
}

#[tokio::test(flavor = "multi_thread")]
async fn work_is_asked_to_end_before_the_server_stops_and_none_begins_after() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    client.say("stay").await;
    assert_eq!(client.hear().await, "staying");
    client.say("work").await;
    assert_eq!(client.ask("echo begun").await, "begun");
    let visit = async {
        assert_eq!(client.hear().await, "work stops");
        assert_eq!(client.hear().await, "gone");
        client.say("work").await;
        assert_eq!(client.hear().await, "gone no work begins now");
        client.say("bye").await;
    };

    let ended = tokio::time::timeout(PATIENCE, async {
        tokio::join!(house.service.finish(Duration::from_secs(5)), visit)
    });

    assert!(ended.await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn work_has_a_limit_and_its_trouble_is_told_by_name() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    for _ in 0..MOST {
        client.say("work").await;
    }
    client.say("work").await;
    assert_eq!(client.hear().await, "gone no work begins now");

    client.say("trouble delivery unreachable").await;
    assert_eq!(client.ask("echo told").await, "told");
    let troubles = house.service.troubles();
    assert_eq!(
        troubles,
        [("delivery".to_owned(), "unreachable".to_owned())]
    );

    client.say("trouble delivery").await;
    assert_eq!(client.ask("echo solved").await, "solved");
    assert!(house.service.troubles().is_empty());
}
