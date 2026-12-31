use std::time::{Duration, Instant};

use acloud_core::testing::rights::open_connections;
use tokio::runtime::Runtime;

use crate::component_http::part_client::{FIRST, Site};

const PATIENCE: Duration = Duration::from_secs(30);
const LOOK: Duration = Duration::from_millis(50);

#[test]
fn a_server_that_is_gone_holds_no_connection_to_the_database() {
    let serving = Runtime::new().expect("runtime");
    let site = serving.block_on(async {
        let site = Site::open("none").await;
        let mut client = site.connect(FIRST).await;
        assert_eq!(client.ask("echo here").await, "here");
        site
    });
    let [(_, url), ..] = site.world.database.environment();

    drop(site);
    drop(serving);

    let looking = Runtime::new().expect("runtime");
    let left = looking.block_on(async {
        let since = Instant::now();
        loop {
            let left = open_connections(&url).await.expect("connections");
            if left == 0 || since.elapsed() > PATIENCE {
                return left;
            }
            tokio::time::sleep(LOOK).await;
        }
    });
    assert_eq!(left, 0);
}
