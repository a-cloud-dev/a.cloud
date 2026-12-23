use std::net::IpAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use acloud_core::capabilities::{ApprovedServer, CapabilityError};
use acloud_core::net::{is_public, is_reachable_inside};
use acloud_platform::Outbound;
use serde_json::json;

use crate::drive::MAIN;
use crate::harness::{Env, NOTES};
use crate::web::{LOCAL, OWN, PRIVATE, Web};

const VALUE: &str = "hunter2-very-secret";
const DECLARED: &str = "api.example.test";

fn no_public_address(_: IpAddr) -> bool {
    false
}

fn this_machine(address: IpAddr) -> bool {
    address == LOCAL
}

async fn in_my_network() -> (Web, Env) {
    let web = Web::start().await;
    let outbound = Outbound {
        permits: no_public_address,
        permits_inside: this_machine,
        ..web.outbound()
    };
    let env = Env::with_outbound(outbound).await;
    (web, env)
}

fn entry(web: &Web, host: &str, in_network: bool) -> ApprovedServer {
    ApprovedServer {
        need: "requests".into(),
        host: host.into(),
        port: i32::from(web.port),
        in_network,
        ca: None,
    }
}

async fn approve(env: &Env, server: &ApprovedServer) {
    env.capabilities
        .approve_server((MAIN, NOTES), server, env.ada)
        .await
        .unwrap();
}

async fn step(env: &Env, step: &[&str]) -> String {
    env.notes(&[step]).await.remove(0)
}

async fn get(env: &Env, url: &str, headers: &[&str]) -> String {
    let mut wanted = vec!["http", "get", url, "", "0"];
    wanted.extend_from_slice(headers);
    step(env, &wanted).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_the_own_network_is_reached_with_its_secret() {
    let (web, env) = in_my_network().await;
    approve(&env, &entry(&web, OWN, true)).await;

    let listed = step(&env, &["servers", "requests"]).await;
    let kept = step(&env, &["secret-set", "key", VALUE, OWN]).await;
    let line = get(&env, &web.url(OWN, "/run"), &["authorization=bearer:key"]).await;

    assert_eq!(listed, format!("ok:{OWN}:{}", web.port));
    assert_eq!(kept, "ok:");
    assert_eq!(line, "ok:200|hello");
    let head = web.seen()[0].head.clone();
    assert!(head.contains(&format!("authorization: Bearer {VALUE}")));
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_tick_and_without_an_entry_nothing_is_sent() {
    let (web, env) = in_my_network().await;

    let unknown = get(&env, &web.url(OWN, "/"), &[]).await;
    approve(&env, &entry(&web, OWN, false)).await;
    let unticked = get(&env, &web.url(OWN, "/"), &[]).await;

    assert_eq!([unknown, unticked], ["err:denied:"; 2]);
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn loopback_link_local_and_metadata_are_refused_even_with_the_tick() {
    let web = Web::start().await;
    let real = Outbound {
        permits: is_public,
        permits_inside: is_reachable_inside,
        ..web.outbound()
    };
    let env = Env::with_outbound(real).await;
    approve(&env, &entry(&web, OWN, true)).await;

    for address in ["127.0.0.1", "::1", "169.254.169.254", "fe80::1", "0.0.0.0"] {
        web.names.answer(OWN, &[&[address.parse().unwrap()]]);
        let line = get(&env, &web.url(OWN, "/"), &[]).await;
        assert_eq!(line, "err:denied:", "{address}");
    }
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tick_opens_only_the_entered_server() {
    let (web, env) = in_my_network().await;
    approve(&env, &entry(&web, OWN, true)).await;
    web.names.answer("10.0.0.9", &[&[PRIVATE]]);

    let other_port = get(&env, &format!("https://{OWN}/"), &[]).await;
    let declared = get(&env, &web.url(DECLARED, "/"), &[]).await;
    for inside in [web.url(DECLARED, "/"), "https://10.0.0.9/".to_owned()] {
        let url = web.url(OWN, &format!("/redirect?{inside}"));
        assert_eq!(get(&env, &url, &[]).await, "err:denied:", "{inside}");
    }

    assert_eq!([other_port, declared], ["err:denied:"; 2]);
    assert_eq!(web.seen().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_stays_with_its_server_and_goes_with_it() {
    let (web, env) = in_my_network().await;
    approve(&env, &entry(&web, OWN, true)).await;
    step(&env, &["secret-set", "key", VALUE, OWN]).await;

    let elsewhere = get(&env, &web.url(DECLARED, "/"), &["x-key=secret:key"]).await;
    env.capabilities
        .remove_server((MAIN, NOTES), (OWN, i32::from(web.port)), env.ada)
        .await
        .unwrap();
    let gone = get(&env, &web.url(OWN, "/"), &[]).await;
    let forgotten = step(&env, &["secret-is-set", "key"]).await;

    assert_eq!([elsewhere, gone], ["err:denied:"; 2]);
    assert_eq!(forgotten, "ok:false");
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_administrator_enters_a_server_and_only_by_name() {
    let (web, env) = in_my_network().await;

    let by_bob = env
        .capabilities
        .approve_server((MAIN, NOTES), &entry(&web, OWN, true), env.bob)
        .await;
    let unasked = ApprovedServer {
        need: "other".into(),
        ..entry(&web, OWN, false)
    };
    let undeclared = env
        .capabilities
        .approve_server((MAIN, NOTES), &unasked, env.ada)
        .await;
    for host in ["127.0.0.1", "[::1]", "localhost:1", "a b.test", ""] {
        let refused = env
            .capabilities
            .approve_server((MAIN, NOTES), &entry(&web, host, false), env.ada)
            .await;
        assert!(refused.is_err(), "{host}");
    }

    assert!(matches!(by_bob, Err(CapabilityError::Denied)));
    assert!(matches!(undeclared, Err(CapabilityError::Invalid(_))));
    assert_eq!(step(&env, &["servers", "requests"]).await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_of_a_secret_needs_a_bounded_lifetime() {
    let (web, env) = in_my_network().await;
    approve(&env, &entry(&web, OWN, true)).await;
    step(&env, &["secret-set", "key", VALUE, OWN]).await;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let claims = |after: Duration| json!({"exp": (now + after).as_secs()}).to_string();
    let hours = |count: u64| Duration::from_secs(count * 60 * 60);

    let token = step(&env, &["sign-jwt", "key", &claims(hours(1))]).await;
    for refused in [claims(Duration::ZERO), claims(hours(7)), "{}".to_owned()] {
        let line = step(&env, &["sign-jwt", "key", &refused]).await;
        assert!(line.starts_with("err:invalid:"), "{line}");
    }
    let unknown = step(&env, &["sign-jwt", "nothing", &claims(hours(1))]).await;

    assert!(
        token.starts_with("ok:") && token.split('.').count() == 3,
        "{token}"
    );
    assert!(!token.contains(VALUE));
    assert_eq!(unknown, "err:denied:");
}
