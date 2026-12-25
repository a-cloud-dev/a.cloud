use std::time::Duration;

use acloud_runtime::ServiceLimits;

use super::house::{Client, House, PATIENCE};

const SOON: Duration = Duration::from_secs(3);

fn eight_places() -> ServiceLimits {
    ServiceLimits {
        max_connections: 8,
        ..ServiceLimits::default()
    }
}

async fn is_refused(house: &House) -> bool {
    Client::new(house.dial().await).is_closed_within(SOON).await
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_get_at_most_three_quarters_of_the_places() {
    let house = House::open(eight_places()).await;
    let mut strangers = Vec::new();
    for _ in 0..6 {
        strangers.push(house.enter().await);
    }

    assert!(is_refused(&house).await);

    drop(strangers.pop());
    let free = async {
        while house.service.load().connections > 5 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(PATIENCE, free).await.unwrap();
    house.enter().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rest_is_for_signed_in_people_and_their_addresses() {
    let house = House::open(eight_places()).await;
    let mut anna = house.enter_encrypted().await;
    assert_eq!(anna.ask("login anna right").await, "you are anna");
    let mut others = Vec::new();
    for _ in 0..7 {
        others.push(house.enter().await);
    }

    assert!(is_refused(&house).await);
}
