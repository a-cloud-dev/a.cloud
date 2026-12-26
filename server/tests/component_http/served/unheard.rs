use std::time::{Duration, Instant};

use super::*;
use crate::component_http::clock::mute;
use crate::component_http::part_client::WITHDRAWN;

const LOOK: Duration = Duration::from_millis(50);

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_knows_a_withdrawn_address_in_time() {
    let mut doors = doors().await;
    mute(&doors.world.app).await;
    let second = doors.world.database.node(&[]).await;
    let cloud = second.resolve::<Cloud>().await;
    doors.router = app::http::server::router(&second, &cloud);
    let path = format!("{SYNC}/a");
    assert_eq!(doors.ask("PROPFIND", &path, &[]).await.status, 207);

    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let (status, body) = doors
        .world
        .admin_send("PUT", &desired, json!({ "enabled": false }))
        .await;
    assert_eq!(status, 302, "{body}");

    let since = Instant::now();
    while doors.ask("PROPFIND", &path, &[]).await.status == 207 {
        assert!(since.elapsed() < WITHDRAWN, "{:?}", since.elapsed());
        tokio::time::sleep(LOOK).await;
    }
}
