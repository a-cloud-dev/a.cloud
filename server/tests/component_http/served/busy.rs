use acloud_core::Cloud;
use acloud_core::testing::holds::hold_audit;
use laravel::testing::prelude::*;

use super::{Doors, SYNC, doors_of};
use crate::component_http::world::World;

const ONE_CONNECTION: [(&str, &str); 1] = [("DB_MAX_CONNECTIONS", "1")];

async fn narrow() -> Doors {
    doors_of(World::configured(&ONE_CONNECTION).await).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_never_holds_one_connection_while_it_waits_for_another() {
    let doors = narrow().await;
    let basic = [("authorization", doors.basic.as_str())];
    let upload = format!("{SYNC}/a");
    let large = format!("{SYNC}/large");

    let (read, written, listed, page) = tokio::join!(
        doors.ask("REPORT", &large, &[]),
        doors.send("PUT", &upload, &basic, vec![0xff; 1024 * 1024]),
        doors.ask("PROPFIND", &upload, &[]),
        doors.world.app.get("/files").acting_as(&doors.world.member),
    );

    assert_eq!(read.status, 207, "{}", read.body);
    assert!(written.body.contains("blob 1048576"), "{}", written.status);
    assert_eq!(listed.status, 207, "{}", listed.body);
    page.assert_ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_free_connection_everyone_is_asked_to_try_again() {
    let doors = narrow().await;
    let cloud = doors.world.app.resolve::<Cloud>().await;
    let held = hold_audit(&cloud.db).await.expect("the only connection");
    let app = &doors.world.app;
    let path = format!("{SYNC}/a");

    let (served, page, data) = tokio::join!(
        doors.ask("PROPFIND", &path, &[]),
        app.get("/files").acting_as(&doors.world.member),
        app.get("/files")
            .acting_as(&doors.world.member)
            .header("accept", "application/json"),
    );
    drop(held);

    assert_eq!((served.status, served.header("retry-after")), (503, "5"));
    for answer in [page, data] {
        let wait = answer.headers().get("retry-after");
        let wait = wait.and_then(|value| value.to_str().ok());
        assert_eq!((answer.status().as_u16(), wait), (503, Some("5")));
    }
}
