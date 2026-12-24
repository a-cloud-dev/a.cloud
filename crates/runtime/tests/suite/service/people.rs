use std::{sync::atomic::Ordering, time::Duration};

use acloud_runtime::*;

use super::house::House;

const SOON: Duration = Duration::from_secs(5);

#[tokio::test]
async fn a_step_runs_in_the_name_of_the_person_on_the_connection() {
    let house = House::open(ServiceLimits::default()).await;
    let mut anna = house.enter_encrypted().await;
    let mut ben = house.enter_encrypted().await;

    assert_eq!(anna.ask("login anna right").await, "you are anna");
    assert_eq!(ben.ask("login ben right").await, "you are ben");

    assert_eq!(anna.ask("mine who").await, "step anna");
    assert_eq!(ben.ask("mine who").await, "step ben");
    assert_eq!(anna.ask("step who").await, "step nobody");
}

#[tokio::test]
async fn nobody_acts_as_a_person_without_a_right_password() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter_encrypted().await;

    assert_eq!(client.ask("login anna wrong").await, "you are nobody");

    let refused = "refused nobody is signed in on this connection";
    assert_eq!(client.ask("mine who").await, refused);
    assert_eq!(client.ask("login anna right").await, "you are anna");
    assert_eq!(client.ask("login ben right").await, "you are nobody");
    assert_eq!(client.ask("mine who").await, "step anna");
}

#[tokio::test]
async fn a_password_is_not_taken_on_a_plain_connection() {
    let house = House::open(ServiceLimits::default()).await;
    let mut plain = house.enter().await;

    assert_eq!(plain.ask("login anna right").await, "you are nobody");

    assert_eq!(plain.ask("secure").await, "go");
    let mut secured = house.encrypt(plain.into_inner()).await;
    assert_eq!(secured.ask("login anna right").await, "you are anna");
}

#[tokio::test]
async fn a_withdrawn_person_loses_the_connection_and_others_stay() {
    let house = House::open(ServiceLimits::default()).await;
    let mut anna = house.enter_encrypted().await;
    let mut ben = house.enter_encrypted().await;
    anna.ask("login anna right").await;
    ben.ask("login ben right").await;

    house.host.gone.lock().unwrap().insert(4);
    house.service.review().await.unwrap();

    assert!(anna.is_closed_within(SOON).await);
    assert_eq!(ben.ask("echo here").await, "here");
}

#[tokio::test]
async fn who_is_withdrawn_while_signing_in_does_not_come_in() {
    let house = House::open(ServiceLimits::default()).await;
    let mut anna = house.enter_encrypted().await;
    let held = house.host.sign_ins.acquire_many(100).await.unwrap();
    anna.say("login anna right").await;

    house.host.gone.lock().unwrap().insert(4);
    house.service.review().await.unwrap();
    drop(held);

    assert!(anna.is_closed_within(SOON).await);
}

#[tokio::test]
async fn an_address_that_is_not_allowed_reaches_nothing() {
    let house = House::open(ServiceLimits::default()).await;
    let mut known = house.enter().await;
    house.host.is_closed_house.store(true, Ordering::SeqCst);

    let stranger = house.dial().await;

    let mut stranger = super::house::Client::new(stranger);
    assert_eq!(stranger.hear().await, "");
    house.service.review().await.unwrap();
    assert!(known.is_closed_within(SOON).await);
}

#[tokio::test]
async fn a_step_the_server_loses_is_answered_too() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;

    assert_eq!(client.ask("step lost").await, "refused this step failed");

    assert_eq!(client.ask("step upper on").await, "step ON");
}
