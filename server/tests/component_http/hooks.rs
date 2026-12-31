use std::collections::BTreeMap;
use std::time::Duration;

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;
use acloud_core::testing::hooks::{
    add_old_repeats, age_repeats, hook_rows, old_repeats, queued_hooks,
};
use acloud_platform::{Claim, Delivery, Work, WorkQueue};
use hmac::{Hmac, Mac};
use laravel::testing::prelude::*;
use serde_json::json;
use sha2::Sha256;

use crate::component_http::fixtures::Fixture;
use crate::component_http::work::{activate, enqueue, errors_within, install};
use crate::component_http::world::World;

pub(super) const PLUGIN: &str = "hooked";
pub(super) const SECRET: &str = "test-only-hook-secret";
const SIGNATURE: &str = "x-hub-signature-256";
pub(super) const PUSH: &[u8] = br#"{"ref":"refs/heads/main","commits":1}"#;
pub(super) const SENDER: [u8; 4] = [192, 0, 2, 10];
const OTHER_SENDER: [u8; 4] = [198, 51, 100, 4];
pub(super) const WAIT: Duration = Duration::from_secs(20);
const LONGER_THAN_A_PAUSE: i64 = 2 * 60 * 60 * 1_000_000;
const SECTIONS: &str = "[capabilities]\nscopes = [\"acloud:platform/webhooks\"]\n\
    [[jobs]]\nname = \"run\"\n[webhooks.git]\ntitle = { en = \"Hear about pushes\" }\n\
    signature = { scheme = \"hmac-sha256\", header = \"X-Hub-Signature-256\", prefix = \"sha256=\" }\n";

pub(super) struct Hooked {
    pub(super) world: World,
    pub(super) digest: String,
    pub(super) path: String,
}

async fn granted(world: &World, digest: &str, granted: bool) {
    let body = json!({
        "plugin": PLUGIN, "digest": digest,
        "capability": "acloud:platform/webhooks", "granted": granted,
    });
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/grants", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

pub(super) async fn opened() -> Hooked {
    let world = World::new().await;
    let digest = install(&world, PLUGIN, Fixture::Hooked, SECTIONS).await;
    let (status, body) = activate(&world, &[(PLUGIN, &digest)]).await;
    assert_eq!(status, 302, "{body}");
    granted(&world, &digest, true).await;
    enqueue(&world, PLUGIN, &digest, "\"open project-7\"", 1).await;
    let answered = errors_within(&world, PLUGIN, 1, WAIT).await;
    let start = answered[0].find("/hooks/").expect("an address");
    Hooked {
        path: answered[0][start..].to_owned(),
        world,
        digest,
    }
}

pub(super) fn signed(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any length");
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

pub(super) async fn post(hooked: &Hooked, path: &str, signature: Option<&str>, body: &[u8]) -> u16 {
    post_from(hooked, SENDER, path, signature, body).await
}

pub(super) async fn post_from(
    hooked: &Hooked,
    sender: [u8; 4],
    path: &str,
    signature: Option<&str>,
    body: &[u8],
) -> u16 {
    let mut request = hooked.world.app.post(path).with_ip(sender);
    if let Some(signature) = signature {
        request = request.header(SIGNATURE, signature);
    }
    request.body(body.to_vec()).await.status().as_u16()
}

pub(super) async fn queued(hooked: &Hooked) -> i64 {
    let cloud = hooked.world.app.resolve::<Cloud>().await;
    queued_hooks(&cloud.db, PLUGIN).await.expect("work")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_report_reaches_the_handler_once() {
    let hooked = opened().await;
    let signature = signed(SECRET, PUSH);

    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        202
    );
    let answered = errors_within(&hooked.world, PLUGIN, 2, WAIT).await;
    let expected = format!("told project-7 {}", String::from_utf8_lossy(PUSH));
    assert_eq!(answered[1], expected);

    let cloud = hooked.world.app.resolve::<Cloud>().await;
    age_repeats(&cloud.db, 60 * 24 * 60 * 60)
        .await
        .expect("age");
    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        202
    );
    assert_eq!(queued(&hooked).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_clears_old_memory_in_small_steps() {
    let hooked = opened().await;
    let cloud = hooked.world.app.resolve::<Cloud>().await;
    let signature = signed(SECRET, PUSH);
    let first = post(&hooked, &hooked.path, Some(&signature), PUSH).await;
    add_old_repeats(&cloud.db, 250).await.expect("old rows");
    let other = b"another report";
    let signature = signed(SECRET, other);

    let second = post(&hooked, &hooked.path, Some(&signature), other).await;

    assert_eq!((first, second), (202, 202));
    assert_eq!(old_repeats(&cloud.db).await.expect("count"), 150);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guessed_address_is_one_404_whatever_it_guesses() {
    let hooked = opened().await;
    let signature = signed(SECRET, PUSH);
    let (start, key) = hooked.path.rsplit_once('/').expect("a key");
    assert!(key.len() >= 22, "128 bits: {key}");

    let wrong_key = format!("{start}/{}", "A".repeat(key.len()));
    let wrong_plugin = hooked.path.replace("/hooks/", "/hooks/other-");
    for path in [wrong_key, wrong_plugin, format!("{}x", hooked.path)] {
        assert_eq!(
            post(&hooked, &path, Some(&signature), PUSH).await,
            404,
            "{path}"
        );
    }
    assert_eq!(queued(&hooked).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forged_missing_or_oversized_report_never_runs_the_app() {
    let hooked = opened().await;
    let of_another_secret = signed("not-the-secret", PUSH);
    let of_another_body = signed(SECRET, b"{}");

    for signature in [
        Some(of_another_secret.as_str()),
        Some(&of_another_body),
        Some("sha256=00"),
        None,
    ] {
        assert_eq!(post(&hooked, &hooked.path, signature, PUSH).await, 401);
    }
    let huge = vec![b'a'; 1024 * 1024 + 1];
    let signature = signed(SECRET, &huge);
    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), &huge).await,
        413
    );
    assert_eq!(queued(&hooked).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_flood_of_one_sender_is_limited_and_others_still_arrive() {
    let hooked = opened().await;
    let mut answers = Vec::new();
    for _ in 0..200 {
        answers.push(post(&hooked, &hooked.path, Some("sha256=00"), PUSH).await);
    }
    assert!(answers.contains(&429));

    let signature = signed(SECRET, PUSH);
    let other = post_from(&hooked, OTHER_SENDER, &hooked.path, Some(&signature), PUSH).await;
    assert_eq!(other, 202);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_is_gone_when_the_app_may_no_longer() {
    let hooked = opened().await;
    let signature = signed(SECRET, PUSH);

    granted(&hooked.world, &hooked.digest, false).await;
    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        404
    );
    granted(&hooked.world, &hooked.digest, true).await;

    enqueue(
        &hooked.world,
        PLUGIN,
        &hooked.digest,
        "\"close project-7\"",
        1,
    )
    .await;
    tokio::time::timeout(WAIT, async {
        while post(&hooked, &hooked.path, Some("sha256=00"), PUSH).await != 404 {
            hooked
                .world
                .app
                .tick("plugin-work")
                .await
                .expect("the tick");
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await
    .expect("the address is closed");
    assert_eq!(queued(&hooked).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_is_gone_when_the_app_is_switched_off() {
    let hooked = opened().await;
    let signature = signed(SECRET, PUSH);

    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let (status, body) = hooked
        .world
        .admin_send("PUT", &desired, json!({ "enabled": false }))
        .await;
    assert_eq!(status, 302, "{body}");

    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        404
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_used_address_can_be_replaced_by_a_new_one() {
    let hooked = opened().await;
    let signature = signed(SECRET, PUSH);
    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        202
    );
    errors_within(&hooked.world, PLUGIN, 2, WAIT).await;

    let again = "\"open project-7\"";
    enqueue(&hooked.world, PLUGIN, &hooked.digest, again, 1).await;
    let fresh = tokio::time::timeout(WAIT, async {
        loop {
            let answered = errors_within(&hooked.world, PLUGIN, 2, WAIT).await;
            let last = answered.last().expect("an answer");
            if let Some(start) = last.find("/hooks/")
                && last[start..] != hooked.path
            {
                return last[start..].to_owned();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("a new address");
    let fresh = fresh.as_str();
    assert_eq!(post(&hooked, fresh, Some(&signature), PUSH).await, 202);
    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        404
    );
}

async fn failed_report(queue: &WorkQueue, now: i64) -> Option<Delivery> {
    let claim = Claim {
        by: "server-test",
        now,
        running: &BTreeMap::new(),
        per_plugin: 10,
        limit: 10,
        helped: &[],
    };
    let claimed = queue
        .claim(DEFAULT_COMPONENT_SCOPE, claim)
        .await
        .expect("a claim");
    for one in &claimed {
        queue.failed(one, "it failed", now).await.expect("failed");
    }
    let is_report = |one: &Delivery| matches!(one.work, Work::Webhook { .. });
    claimed.into_iter().find(is_report)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_that_is_given_up_on_is_not_kept() {
    let hooked = opened().await;
    let signature = signed(SECRET, PUSH);
    assert_eq!(
        post(&hooked, &hooked.path, Some(&signature), PUSH).await,
        202
    );
    let cloud = hooked.world.app.resolve::<Cloud>().await;
    let queue = WorkQueue::new(cloud.db.clone());
    let id = hook_rows(&cloud.db, PLUGIN).await.expect("rows")[0].0;
    let mut now = queue.now().await.expect("the time");
    let mut last = None;

    loop {
        now += LONGER_THAN_A_PAUSE;
        let Some(report) = failed_report(&queue, now).await else {
            break;
        };
        last = Some(report);
    }

    let last = last.expect("a report");
    let whole = Work::Webhook {
        about: "project-7".into(),
        body: PUSH.to_vec(),
    };
    assert_eq!((last.id, last.attempt, last.work), (id, 10, whole));
    let kept = hook_rows(&cloud.db, PLUGIN).await.expect("rows");
    assert_eq!(kept, [(id, "{}".to_owned())]);
}
