use std::time::{Duration, Instant};

use acloud_core::capabilities::{AppBlobs, Uploader, Uploads};
use futures_util::{StreamExt, stream};

use super::*;

const BIG: usize = 5 * 1024 * 1024;

async fn until_waiting(doors: &Doors, wanted: i64) {
    let cloud = doors.world.app.resolve::<Cloud>().await;
    let uploads = Uploads::new(AppBlobs::new(cloud.db.clone(), cloud.blobs.clone()));
    let by = Uploader {
        tenant: "default",
        plugin: PLUGIN,
        user: doors.world.member.user.id,
    };
    let started = Instant::now();
    while uploads.waiting(by).await.expect("counted") != wanted {
        assert!(started.elapsed() < Duration::from_secs(20), "{wanted}");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_leaves_frees_its_upload_at_once() {
    let doors = doors().await;
    let request = Request::put(format!("{SYNC}/slow"))
        .header("host", "cloud.test")
        .header("x-acloud-zone", "admin")
        .header("authorization", &doors.basic)
        .body(Body::from(vec![b'x'; BIG]))
        .expect("a request");
    let asking = tokio::spawn(doors.router.clone().oneshot(request));

    until_waiting(&doors, 1).await;
    asking.abort();

    assert!(asking.await.expect_err("left early").is_cancelled());
    until_waiting(&doors, 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_body_that_stops_moving_is_given_up() {
    let doors = doors().await;
    let start = stream::iter([Ok::<_, std::io::Error>(vec![b'x'; 100])]);
    let request = Request::put(format!("{SYNC}/stalled"))
        .header("host", "cloud.test")
        .header("x-acloud-zone", "admin")
        .header("authorization", &doors.basic)
        .body(Body::from_stream(start.chain(stream::pending())))
        .expect("a request");

    let asking = doors.router.clone().oneshot(request);
    let answered = tokio::time::timeout(Duration::from_secs(60), asking)
        .await
        .expect("an answer")
        .expect("a response");

    assert_eq!(answered.status().as_u16(), 408);
}
