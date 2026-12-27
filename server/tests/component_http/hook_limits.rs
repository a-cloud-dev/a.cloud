use std::time::Duration;

use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::hooks::{
    Hooked, PLUGIN, PUSH, SECRET, SENDER, WAIT, opened, post, post_from, queued, signed,
};
use crate::component_http::work::{enqueue, errors_within};

const INSIDE: [u8; 4] = [10, 8, 0, 5];
const MAX_BODY: usize = 1024 * 1024;

async fn asked(hooked: &Hooked, command: &str) {
    let input = format!("\"{command} project-7\"");
    enqueue(&hooked.world, PLUGIN, &hooked.digest, &input, 1).await;
}

async fn one_waiting(hooked: &Hooked) {
    let signature = signed(SECRET, PUSH);
    assert_eq!(
        post(hooked, &hooked.path, Some(&signature), PUSH).await,
        202
    );
    assert_eq!(queued(hooked).await, 1);
}

async fn none_waits(hooked: &Hooked, command: &str) {
    let gone = tokio::time::timeout(WAIT, async {
        while queued(hooked).await > 0 {
            hooked
                .world
                .app
                .tick("plugin-work")
                .await
                .expect("the tick");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    assert!(gone.is_ok(), "a report still waits after {command}");
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_or_changing_a_hook_drops_what_waits_for_it() {
    for command in ["close", "open", "secret"] {
        let hooked = opened().await;
        one_waiting(&hooked).await;

        asked(&hooked, command).await;

        none_waits(&hooked, command).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_full_hook_leaves_the_others_of_the_app_open() {
    let hooked = opened().await;
    enqueue(
        &hooked.world,
        PLUGIN,
        &hooked.digest,
        "\"open project-8\"",
        1,
    )
    .await;
    let answered = errors_within(&hooked.world, PLUGIN, 2, WAIT).await;
    let start = answered[1].find("/hooks/").expect(&answered[1]);
    let other = answered[1][start..].to_owned();

    let mut answers = Vec::new();
    for report in 0..101 {
        let body = format!("{{\"n\":{report}}}");
        let signature = signed(SECRET, body.as_bytes());
        answers.push(post(&hooked, &hooked.path, Some(&signature), body.as_bytes()).await);
    }
    let signature = signed(SECRET, PUSH);
    let beside = post_from(&hooked, [198, 51, 100, 4], &other, Some(&signature), PUSH).await;

    assert!(answers[..100].iter().all(|answer| *answer == 202));
    assert_eq!([answers[100], beside], [429, 202]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_largest_report_taken_at_the_door_reaches_the_handler() {
    let hooked = opened().await;
    let body = vec![b'a'; MAX_BODY];
    let larger = vec![b'a'; MAX_BODY + 1];

    let taken = post(&hooked, &hooked.path, Some(&signed(SECRET, &body)), &body).await;
    let refused = post(
        &hooked,
        &hooked.path,
        Some(&signed(SECRET, &larger)),
        &larger,
    )
    .await;

    assert_eq!([taken, refused], [202, 413]);
    let answered = errors_within(&hooked.world, PLUGIN, 2, WAIT).await;
    assert!(
        answered[1].starts_with("told project-7 aaaa"),
        "{}",
        answered[1]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_key_is_a_404_before_the_body_is_read() {
    let hooked = opened().await;
    let (start, key) = hooked.path.rsplit_once('/').expect("a key");
    let wrong = format!("{start}/{}", "A".repeat(key.len()));

    let response = hooked
        .world
        .app
        .post(&wrong)
        .with_ip(SENDER)
        .header("content-type", "application/json")
        .body(b"{broken".to_vec())
        .await;

    assert_eq!(response.status().as_u16(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_signatures_do_not_use_up_the_limit_of_a_hook() {
    let hooked = opened().await;
    let mut wrong = Vec::new();
    for sender in 1..=6 {
        for _ in 0..100 {
            let from = [198, 51, 100, sender];
            wrong.push(post_from(&hooked, from, &hooked.path, Some("sha256=00"), PUSH).await);
        }
    }

    let signature = signed(SECRET, PUSH);
    let right = post(&hooked, &hooked.path, Some(&signature), PUSH).await;

    assert_eq!(right, 202);
    let checked = wrong.iter().filter(|answer| **answer == 401).count();
    assert!((30..100).contains(&checked), "{checked}");
    assert!(wrong.iter().all(|answer| [401, 429].contains(answer)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_from_outside_the_zone_of_the_app_looks_like_an_unknown_key() {
    let hooked = opened().await;
    let zones = json!({"zones": [
        {"id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public"},
        {"id": "vpn", "label": "VPN", "rank": 10, "cidrs": ["10.8.0.0/16"],
            "proxyHeaderValue": "vpn"},
        {"id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"],
            "proxyHeaderValue": "admin"}]});
    let limited = json!({"policies": [{"targetKind": "plugin", "targetId": PLUGIN,
        "minZoneId": "vpn", "outsideUi": "lock", "maskMetadata": true,
        "allowCrossZoneWriteOnly": false}]});
    for (path, body) in [("zones", zones), ("policies", limited)] {
        let path = format!("/admin/network/{path}");
        let (status, body) = hooked.world.admin_send("PUT", &path, body).await;
        assert!(status < 400, "{status} {body}");
    }
    let signature = signed(SECRET, PUSH);

    let outside = post(&hooked, &hooked.path, Some(&signature), PUSH).await;
    let inside = post_from(&hooked, INSIDE, &hooked.path, Some(&signature), PUSH).await;

    assert_eq!([outside, inside], [404, 202]);
}
