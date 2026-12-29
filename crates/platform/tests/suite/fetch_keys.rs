use acloud_apps::{Change, ComponentGrant};
use acloud_core::iam::By;
use acloud_core::testing::committed;

use crate::harness::{Env, NOTES, SCOPE};
use crate::manifest::manifest;
use crate::signing::{claims, hours, keyed};
use crate::updating::update;
use crate::web::{OWN, Web};

const HOST: &str = "api.example.test";
const VALUE: &str = "hunter2-very-secret";
const SECRETS: &str = "acloud:platform/secrets";

async fn started() -> (Web, Env) {
    let web = Web::start().await;
    let env = Env::with_outbound(web.outbound()).await;
    let step: &[&str] = &["secret-set", "key", VALUE, HOST];
    assert_eq!(env.notes(&[step]).await, ["ok:"]);
    (web, env)
}

async fn permitted(env: &Env, is_allowed: bool) {
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: SECRETS,
        resource: None,
    };
    let digest = blake3::hash(crate::guest::guest()).to_hex().to_string();
    let change = if is_allowed {
        Change::Grant(grant, &digest)
    } else {
        Change::Revoke(grant)
    };
    committed(&env.cloud, async |tx| {
        acloud_apps::permit(tx, SCOPE, change, &By::System("test")).await
    })
    .await
    .unwrap();
}

async fn updated_without_asking(env: &mut Env) {
    let mut manifest = manifest();
    let scopes = manifest["capabilities"]["scopes"].as_array_mut().unwrap();
    scopes.retain(|scope| scope != SECRETS);
    update(env, NOTES, &manifest).await;
}

async fn sent(env: &Env, web: &Web, host: &str, header: &str) -> String {
    let url = web.url(host, "/");
    let step = ["http", "get", &url, "", "0", header];
    env.notes(&[&step]).await.remove(0)
}

#[tokio::test(flavor = "multi_thread")]
async fn no_request_carries_a_key_once_the_app_may_no_longer_keep_keys() {
    let (web, env) = keyed().await;
    let signed = format!("authorization=signed:ticket_key|{}", claims(hours(1)));
    let keys = ["authorization=bearer:key", "x-key=secret:key", &signed];

    permitted(&env, false).await;
    for header in keys {
        let refused = sent(&env, &web, OWN, header).await;
        assert!(refused.starts_with("err:denied:"), "{header} {refused}");
    }
    assert!(web.seen().is_empty());
    let plain = sent(&env, &web, OWN, "x-note=plain:here").await;
    assert_eq!(plain, "ok:200|hello");

    permitted(&env, true).await;
    for header in keys {
        let line = sent(&env, &web, OWN, header).await;
        assert_eq!(line, "ok:200|hello", "{header}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_an_administrator_typed_needs_no_right_the_app_never_asked_for() {
    let (web, mut env) = started().await;
    updated_without_asking(&mut env).await;

    let line = sent(&env, &web, HOST, "authorization=bearer:key").await;

    assert_eq!(line, "ok:200|hello");
    assert!(web.seen()[0].head.contains(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_no_longer_asks_does_not_bring_back_withdrawn_keys() {
    let (web, mut env) = started().await;
    permitted(&env, false).await;

    updated_without_asking(&mut env).await;

    let refused = sent(&env, &web, HOST, "authorization=bearer:key").await;
    assert!(refused.starts_with("err:denied:"), "{refused}");
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_of_a_person_is_sent_only_while_the_app_has_the_right_to_keep_keys() {
    let (web, mut env) = started().await;
    let step = ["secret-set-mine", "mine", VALUE, HOST];
    assert_eq!(env.as_user(env.ada, &step).await, "ok:");
    let headers = ["authorization=bearer:mine", "x-key=secret:mine"];
    for header in headers {
        assert_eq!(sent(&env, &web, HOST, header).await, "ok:200|hello");
    }

    updated_without_asking(&mut env).await;

    let before = web.seen().len();
    for header in headers {
        let refused = sent(&env, &web, HOST, header).await;
        assert!(refused.starts_with("err:denied:"), "{header} {refused}");
    }
    assert_eq!(web.seen().len(), before);
    let typed = sent(&env, &web, HOST, "authorization=bearer:key").await;
    assert_eq!(typed, "ok:200|hello");
}
