use acloud_core::Cloud;
use acloud_platform::testing::app_data::{blob_ids, stray_blob};
use axum::body::Body;
use axum::http::Request;
use futures_util::StreamExt;
use laravel::testing::prelude::*;
use tower::ServiceExt;

use super::super::fixtures::Fixture;
use super::{Doors, OWN, PLUGIN, SYNC, doors};

const MADE: usize = 9 * 1024 * 1024;

async fn left(doors: &Doors) -> Vec<String> {
    let cloud = doors.world.app.resolve::<Cloud>().await;
    blob_ids(&cloud.db, PLUGIN).await.expect("rows")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blob_the_answer_names_is_sent_and_nothing_of_it_stays() {
    let doors = doors().await;

    let answered = doors.ask("GET", &format!("{OWN}/made"), &[]).await;

    assert_eq!(answered.status, 200, "{}", answered.body.len());
    assert_eq!(answered.header("content-type"), "text/csv");
    assert_eq!(answered.body.len(), MADE);
    assert!(answered.body.bytes().all(|byte| byte == b'm'));
    assert_eq!(left(&doors).await, Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_of_four_mebibytes_of_bytes_arrives_whole() {
    let doors = doors().await;

    let answered = doors.ask("GET", &format!("{OWN}/heavy"), &[]).await;

    assert_eq!(answered.status, 200);
    assert_eq!(answered.body.len(), 4 * 1024 * 1024);
    assert!(answered.body.bytes().all(|byte| byte == b'h'));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_leaves_in_the_middle_leaves_no_blob_behind() {
    let doors = doors().await;
    let request = Request::builder()
        .uri(format!("{OWN}/made"))
        .header("host", "cloud.test")
        .header("authorization", &doors.basic)
        .body(Body::empty())
        .expect("a request");

    let response = doors.router.clone().oneshot(request).await.expect("answer");
    let mut body = response.into_body().into_data_stream();
    let first = body.next().await.expect("a chunk").expect("bytes");
    drop(body);

    assert!(first.len() < MADE);
    assert_eq!(left(&doors).await, Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_cannot_name_what_its_call_did_not_make() {
    let doors = doors().await;
    let cloud = doors.world.app.resolve::<Cloud>().await;
    stray_blob(&cloud.db, PLUGIN, "of-another-call")
        .await
        .expect("a row");
    let other = ("front", "of-another-app");
    doors.world.install(other.0, "1.0.0", Fixture::Front).await;
    stray_blob(&cloud.db, other.0, other.1)
        .await
        .expect("a row");

    for guessed in ["of-another-call", other.1, "of-nobody"] {
        let answered = doors
            .ask("GET", &format!("{OWN}/named?{guessed}"), &[])
            .await;
        assert_eq!(answered.status, 502, "{guessed}: {}", answered.body);
    }
    assert_eq!(left(&doors).await, vec!["of-another-call".to_owned()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn large_bodies_cross_in_both_directions() {
    let doors = doors().await;
    let basic = [("authorization", doors.basic.as_str())];

    let answered = doors.ask("REPORT", &format!("{SYNC}/large"), &[]).await;
    assert_eq!(
        (answered.status, answered.body.len()),
        (207, 3 * 1024 * 1024)
    );

    for (body, seen) in [
        (vec![b'a'; 2 * 1024 * 1024], "text 2097152 "),
        (vec![b'a'; 6 * 1024 * 1024], "blob 6291456"),
        (vec![0xff; 100], "bytes 100"),
        (vec![0xff; 1024 * 1024], "blob 1048576"),
    ] {
        let answered = doors.send("PUT", &format!("{SYNC}/a"), &basic, body).await;
        assert!(answered.body.contains(seen), "{seen}: {}", answered.status);
    }
}

async fn api(doors: &Doors, path: &str) -> (u16, String, String) {
    let response = doors
        .world
        .app
        .get(format!("/plugins/{PLUGIN}/api/{path}"))
        .acting_as(&doors.world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let kind = response.headers().get("content-type");
    let kind = kind
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let kind = kind.to_owned();
    (response.status().as_u16(), kind, response.text())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_apps_own_routes_answer_with_a_blob_by_the_same_rule() {
    let doors = doors().await;

    let (status, kind, body) = api(&doors, "made").await;
    assert_eq!((status, kind.as_str()), (200, "text/csv"), "{}", body.len());
    assert_eq!(body.len(), MADE);
    assert_eq!(left(&doors).await, Vec::<String>::new());

    let (status, _, body) = api(&doors, "named?of-nobody").await;
    assert_eq!(status, 502, "{body}");
}
