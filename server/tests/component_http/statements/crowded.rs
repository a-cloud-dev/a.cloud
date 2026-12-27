use std::future::ready;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{Counted, PLUGIN};

const MORE_THAN_HAVE_ROOM: usize = 12;
const NO_ROOM: u16 = 503;

async fn first_refused(counted: &Counted, headers: &[(&str, &str)]) -> TestResponse {
    let asked = (0..MORE_THAN_HAVE_ROOM).map(|_| async {
        let mut request = counted
            .world
            .app
            .get(format!("/apps/{PLUGIN}/work"))
            .header("x-acloud-zone", "admin");
        for (name, value) in headers {
            request = request.header(name, *value);
        }
        request.acting_as(&counted.world.member).await
    });
    let asked: FuturesUnordered<_> = asked.collect();
    let mut without_room = asked.filter(|answer| ready(answer.status().as_u16() == NO_ROOM));
    without_room.next().await.expect("a refusal")
}

fn wait(refused: &TestResponse) -> Option<&str> {
    refused.headers().get("retry-after")?.to_str().ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_the_server_has_no_room_for_says_that_it_is_busy_and_nothing_technical() {
    let counted = Counted::with_the_app().await;

    let refused = first_refused(&counted, &[]).await;

    let told = json!({ "status": NO_ROOM, "message": "Service Unavailable", "busy": true });
    let page = refused.assert_inertia();
    assert_eq!(page.component("Error").prop("error"), Some(&told));
    assert_eq!(page.prop("badges"), Some(&json!({})));
    assert!(!refused.text().contains("deferredProps"));
    assert_eq!(wait(&refused), Some("5"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_the_server_has_no_room_for_is_asked_to_come_again() {
    let counted = Counted::with_the_app().await;
    let call = [("accept", "application/json"), ("x-plugin-call", "1")];

    let refused = first_refused(&counted, &call).await;

    assert_eq!(wait(&refused), Some("5"));
}
