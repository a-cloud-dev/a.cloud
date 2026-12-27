use std::time::Duration;

use app::support::Account;
use axum::Router;
use axum::body::{Body, BodyDataStream};
use axum::http::Request;
use futures_util::StreamExt;
use laravel::testing::prelude::*;
use serde_json::json;
use tower::ServiceExt;

use crate::component_http::badges::installed;
use crate::component_http::world::World;
use crate::support;

const PEOPLE: u8 = 50;
const QUIET: Duration = Duration::from_secs(3);

pub async fn listening(server: &Application, router: &Router, account: &str) -> BodyDataStream {
    let number = account
        .rsplit('-')
        .next()
        .and_then(|last| last.parse().ok());
    let signed_in = server
        .post("/login")
        .with_ip([198, 51, 100, number.unwrap_or(u8::MAX)])
        .header("content-type", "application/json")
        .json(json!({ "login": account, "password": support::PASSWORD }))
        .await;
    let cookies: Vec<String> = signed_in
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok()?.split(';').next().map(str::to_owned))
        .collect();
    let request = Request::builder()
        .uri("/news/stream")
        .header("cookie", cookies.join("; "))
        .header("sec-fetch-site", "same-origin")
        .body(Body::empty())
        .expect("a request");
    let response = router.clone().oneshot(request).await.expect("a response");
    assert_eq!(response.status(), 200);
    response.into_body().into_data_stream()
}

async fn asked(streams: &mut [BodyDataStream]) -> usize {
    heard(streams, "event: badge\n").await.into_iter().sum()
}

pub async fn heard(streams: &mut [BodyDataStream], event: &str) -> Vec<usize> {
    let each = streams.iter_mut().map(|stream| async move {
        let mut heard = String::new();
        while let Ok(Some(Ok(piece))) = tokio::time::timeout(QUIET, stream.next()).await {
            heard.push_str(&String::from_utf8_lossy(&piece));
        }
        heard.matches(event).count()
    });
    futures_util::future::join_all(each).await
}

async fn act(world: &World, path: &str) {
    let response = world
        .app
        .get(format!("/apps/gallery/{path}"))
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn only_the_people_an_app_names_are_asked_for_its_number_again() {
    let (world, _shelf) = installed().await;
    let mut people: Vec<Account> = Vec::new();
    for number in 0..PEOPLE {
        people.push(support::member(&world.app, &format!("person-{number}"), false).await);
    }
    let server = world.database.process().await;
    let router = server.clone().into_router();
    let mut streams = Vec::new();
    for number in 0..PEOPLE {
        streams.push(listening(&server, &router, &format!("person-{number}")).await);
    }
    asked(&mut streams).await;
    let ids: Vec<String> = people.iter().map(|one| one.user.id.to_string()).collect();

    act(&world, "touch/1").await;
    let for_a_change = asked(&mut streams).await;
    act(&world, &format!("tell/{}", ids[0])).await;
    let for_one_named = asked(&mut streams).await;
    act(&world, &format!("person/{}", ids[1])).await;
    let for_one_person = asked(&mut streams).await;
    act(&world, &format!("tell/{}", ids.join(","))).await;
    let for_everyone_named = asked(&mut streams).await;

    let calls = [
        for_a_change,
        for_one_named,
        for_one_person,
        for_everyone_named,
    ];
    assert_eq!(calls, [0, 1, 1, usize::from(PEOPLE)], "calls per message");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn after_a_lost_connection_every_page_asks_for_its_numbers() {
    let (world, _shelf) = installed().await;
    support::member(&world.app, "person-0", false).await;
    support::member(&world.app, "person-1", false).await;
    let server = world.database.process().await;
    let router = server.clone().into_router();
    let mut streams = vec![
        listening(&server, &router, "person-0").await,
        listening(&server, &router, "person-1").await,
    ];
    asked(&mut streams).await;

    let cut = acloud_core::testing::cut_listeners(&world.database.url).await;
    let told = heard(&mut streams, "event: numbers\n").await;

    assert!(cut.is_ok_and(|count| count > 0), "nothing was cut");
    assert!(told.iter().all(|count| *count > 0), "{told:?}");
}
