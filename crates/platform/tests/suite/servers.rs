use std::net::IpAddr;

use acloud_base::net::{is_public, is_reachable_inside};
use acloud_platform::ApprovedServer;
use acloud_platform::Outbound;
use acloud_rights::Error as CapabilityError;

use crate::drive::MAIN;
use crate::harness::{Env, NOTES};
use crate::web::{LOCAL, OWN, PRIVATE, Web};

pub const VALUE: &str = "hunter2-very-secret-and-long-enough";
const DECLARED: &str = "api.example.test";

fn no_public_address(_: IpAddr) -> bool {
    false
}

fn this_machine(address: IpAddr) -> bool {
    address == LOCAL
}

pub async fn in_my_network() -> (Web, Env) {
    let web = Web::start().await;
    let env = Env::with_outbound(inside(&web)).await;
    (web, env)
}

pub fn inside(web: &Web) -> Outbound {
    Outbound {
        permits: no_public_address,
        permits_inside: this_machine,
        ..web.outbound()
    }
}

pub fn entry(web: &Web, host: &str, in_network: bool) -> ApprovedServer {
    ApprovedServer {
        need: "requests".into(),
        host: host.into(),
        port: i32::from(web.port),
        in_network,
        ca: None,
    }
}

pub async fn approve(env: &Env, server: &ApprovedServer) {
    env.capabilities
        .servers
        .approve((MAIN, NOTES), server, &env.cloud.by(env.ada))
        .await
        .unwrap();
}

pub async fn step(env: &Env, step: &[&str]) -> String {
    env.notes(&[step]).await.remove(0)
}

pub async fn get(env: &Env, url: &str, headers: &[&str]) -> String {
    let mut wanted = vec!["http", "get", url, "", "0"];
    wanted.extend_from_slice(headers);
    step(env, &wanted).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_the_own_network_is_reached_with_its_secret() {
    let (web, env) = in_my_network().await;
    approve(&env, &entry(&web, OWN, true)).await;

    let listed = step(&env, &["servers", "requests"]).await;
    let beside = format!("{OWN}:{}", web.port);
    let kept = step(&env, &["secret-set", "key", VALUE, &beside]).await;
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
    let beside = format!("{OWN}:{}", web.port);
    step(&env, &["secret-set", "key", VALUE, &beside]).await;

    let elsewhere = get(&env, &web.url(DECLARED, "/"), &["x-key=secret:key"]).await;
    env.capabilities
        .servers
        .remove(
            (MAIN, NOTES),
            (OWN, i32::from(web.port)),
            &env.cloud.by(env.ada),
        )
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
        .servers
        .approve(
            (MAIN, NOTES),
            &entry(&web, OWN, true),
            &env.cloud.by(env.bob),
        )
        .await;
    let unasked = ApprovedServer {
        need: "other".into(),
        ..entry(&web, OWN, false)
    };
    let undeclared = env
        .capabilities
        .servers
        .approve((MAIN, NOTES), &unasked, &env.cloud.by(env.ada))
        .await;
    for host in ["127.0.0.1", "[::1]", "localhost:1", "a b.test", ""] {
        let refused = env
            .capabilities
            .servers
            .approve(
                (MAIN, NOTES),
                &entry(&web, host, false),
                &env.cloud.by(env.ada),
            )
            .await;
        assert!(refused.is_err(), "{host}");
    }

    assert!(matches!(by_bob, Err(CapabilityError::Denied)));
    assert!(matches!(undeclared, Err(CapabilityError::Invalid(_))));
    assert_eq!(step(&env, &["servers", "requests"]).await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_package_with_servers_and_without_the_right_is_refused() {
    let (_web, env) = in_my_network().await;
    let mut manifest = crate::manifest::manifest();
    let scopes = manifest["capabilities"]["scopes"].as_array_mut().unwrap();
    scopes.retain(|scope| scope != "acloud:platform/servers");

    let staged = crate::staging::stage(&env.cloud, NOTES, "2.0.0", &manifest).await;

    let refused = staged.unwrap_err().to_string();
    assert!(refused.contains("add acloud:platform/servers"), "{refused}");
}
