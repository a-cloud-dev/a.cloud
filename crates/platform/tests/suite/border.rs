use acloud_core::iam::By;
use std::io;

use acloud_platform::testing::RData;
use acloud_platform::testing::rdata::A;
use acloud_platform::testing::{RecordType, resolver_of};
use acloud_platform::{Outward, Surroundings};
use acloud_rights::zones::parse_cidr;

use crate::harness::Env;
use crate::servers::{approve, entry, get};
use crate::web::{LOCAL, OWN, Web};
use crate::withdrawal::{is_closed_in_time, leased};

const DECLARED: &str = "api.example.test";
const CLOUD: &str = "cloud.test";

fn far_away() -> io::Result<Vec<ipnet::IpNet>> {
    Ok(Vec::new())
}

fn right_here() -> io::Result<Vec<ipnet::IpNet>> {
    Ok(parse_cidr("127.0.0.0/8").into_iter().collect())
}

fn unreadable() -> io::Result<Vec<ipnet::IpNet>> {
    Err(io::Error::other("no interfaces"))
}

fn answers(asked: &str, kind: RecordType) -> Option<Vec<RData>> {
    let is_cloud = (asked, kind) == ("cloud.test.", RecordType::A);
    let here = "127.0.0.1".parse().ok()?;
    Some(is_cloud.then_some(RData::A(A(here))).into_iter().collect())
}

async fn beside(surroundings: Surroundings, in_network: bool) -> (Web, Env) {
    let web = Web::start().await;
    let resolver = resolver_of(answers).await;
    let outward = Outward::new(resolver, acloud_base::net::is_public).beside(surroundings);
    let env = Env::behind(web.outbound(), outward).await;
    approve(&env, &entry(&web, OWN, in_network)).await;
    (web, env)
}

async fn lines(web: &Web, env: &Env) -> [String; 2] {
    [
        get(env, &web.url(DECLARED, "/"), &[]).await,
        get(env, &web.url(OWN, "/"), &[]).await,
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_goes_out_when_nothing_of_this_server_is_there() {
    let (web, env) = beside(Surroundings::new(far_away, None), false).await;

    assert_eq!(lines(&web, &env).await, ["ok:200|hello"; 2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_never_reaches_the_networks_and_the_name_of_this_server() {
    for surroundings in [
        Surroundings::new(right_here, None),
        Surroundings::new(far_away, Some(CLOUD.to_owned())),
    ] {
        let (web, env) = beside(surroundings, false).await;

        assert_eq!(lines(&web, &env).await, ["err:denied:"; 2]);
        assert!(web.seen().is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_network_of_the_administrator_is_refused_from_the_next_request_on() {
    let (web, env) = beside(Surroundings::new(far_away, None), false).await;
    assert_eq!(lines(&web, &env).await, ["ok:200|hello"; 2]);

    let networks = [format!("{LOCAL}/32")];
    env.cloud
        .access
        .save_refused(&By::System("test"), &networks)
        .await
        .unwrap();

    assert_eq!(lines(&web, &env).await, ["err:denied:"; 2]);
    assert_eq!(web.seen().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entered_server_of_the_own_network_stays_the_decision_of_the_administrator() {
    let (web, env) = beside(Surroundings::new(right_here, None), true).await;
    let networks = [format!("{LOCAL}/32")];
    env.cloud
        .access
        .save_refused(&By::System("test"), &networks)
        .await
        .unwrap();

    let line = get(&env, &web.url(OWN, "/"), &[]).await;
    assert_eq!(line, "ok:200|hello");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_goes_out_while_the_own_networks_are_unknown() {
    let (web, env) = beside(Surroundings::new(unreadable, None), false).await;

    assert_eq!(lines(&web, &env).await, ["err:unavailable:"; 2]);
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_open_connection_to_a_network_refused_since_carries_no_further_request() {
    let (web, env) = beside(Surroundings::new(far_away, None), false).await;
    for host in [DECLARED, OWN] {
        let url = web.url(host, "/again");
        assert_eq!(get(&env, &url, &[]).await, "ok:200|hello");
    }

    let networks = [format!("{LOCAL}/32")];
    env.cloud
        .access
        .save_refused(&By::System("test"), &networks)
        .await
        .unwrap();

    for host in [DECLARED, OWN] {
        let url = web.url(host, "/again");
        assert_eq!(get(&env, &url, &[]).await, "err:denied:");
    }
    assert_eq!(web.seen().len(), 2, "a refused network heard a request");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kept_connection_to_a_public_host_ends_with_the_rights_it_was_opened_under() {
    let (web, env) = beside(Surroundings::new(far_away, None), false).await;
    let _rights = leased(&env).await;
    let url = web.url(DECLARED, "/again");
    for _ in 0..2 {
        assert_eq!(get(&env, &url, &[]).await, "ok:200|hello");
    }
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(web.dropped(), 0, "the connection was not kept");

    let networks = [format!("{LOCAL}/32")];
    env.cloud
        .access
        .save_refused(&By::System("test"), &networks)
        .await
        .unwrap();

    assert!(
        is_closed_in_time(&web).await,
        "the connection is still open"
    );
    assert_eq!(get(&env, &url, &[]).await, "err:denied:");
    assert_eq!(web.seen().len(), 2);
}
