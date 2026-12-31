use acloud_core::testing::committed;
use std::time::{Duration, Instant};

use acloud_apps::ComponentGrant;
use acloud_core::iam::By;
use acloud_core::{Cloud, CloudConfig};
use acloud_rights::Rights;

use crate::drive::MAIN;
use crate::harness::{Env, NOTES, SCOPE};
use crate::servers::{approve, entry, get, inside};
use crate::switching::turn;
use crate::web::{OWN, Web};

const PROMPT: Duration = Duration::from_secs(4);
const PUBLIC: &str = "api.example.test";

#[derive(Debug, Clone, Copy)]
enum Withdrawal {
    Right,
    Entry,
    App,
}

async fn elsewhere(env: &Env, dir: &tempfile::TempDir) -> Cloud {
    Cloud::open(&CloudConfig {
        database_url: env.database.clone(),
        data: dir.path().to_path_buf(),
        max_connections: 3,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .unwrap()
}

async fn revoke(other: &Cloud, capability: &str, resource: Option<&str>) {
    let grant = ComponentGrant {
        plugin: NOTES,
        capability,
        resource,
    };
    committed(other, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Revoke(grant),
            &By::System("test"),
        )
        .await
    })
    .await
    .unwrap();
}

async fn withdraw(env: &Env, other: &Cloud, what: Withdrawal, port: u16) {
    match what {
        Withdrawal::Right => revoke(other, "acloud:platform/servers", None).await,
        Withdrawal::Entry => env
            .capabilities
            .servers
            .remove(
                (MAIN, NOTES),
                (OWN, i32::from(port)),
                &env.cloud.by(env.ada),
            )
            .await
            .unwrap(),
        Withdrawal::App => turn(other, NOTES, false).await.unwrap(),
    }
}

async fn ready(web: &Web) -> (Env, tempfile::TempDir) {
    let env = Env::with_outbound(inside(web)).await;
    approve(&env, &entry(web, OWN, true)).await;
    (env, tempfile::tempdir().unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_right_an_entered_server_is_not_reached() {
    let web = Web::start().await;
    let (env, dir) = ready(&web).await;
    let other = elsewhere(&env, &dir).await;
    let before = get(&env, &web.url(OWN, "/"), &[]).await;

    withdraw(&env, &other, Withdrawal::Right, web.port).await;
    let after = get(&env, &web.url(OWN, "/"), &[]).await;

    assert_eq!(
        [before.as_str(), after.as_str()],
        ["ok:200|hello", "err:denied:"]
    );
    assert_eq!(web.seen().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn withdrawing_ends_an_answer_that_is_still_arriving() {
    for what in [Withdrawal::Right, Withdrawal::Entry, Withdrawal::App] {
        let web = Web::start().await;
        let (env, dir) = ready(&web).await;
        let other = elsewhere(&env, &dir).await;
        let url = web.url(OWN, "/drip");

        let (line, since) = tokio::join!(get(&env, &url, &[]), async {
            while web.seen().is_empty() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            let since = Instant::now();
            withdraw(&env, &other, what, web.port).await;
            since
        });

        assert_eq!(line, "err:denied:", "{what:?}");
        assert!(since.elapsed() < PROMPT, "{what:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn withdrawing_ends_an_answer_of_a_public_host_that_is_still_arriving() {
    for is_app_off in [false, true] {
        let web = Web::start().await;
        let env = Env::with_outbound(web.outbound()).await;
        let dir = tempfile::tempdir().unwrap();
        let other = elsewhere(&env, &dir).await;
        let url = web.url(PUBLIC, "/drip");

        let (line, since) = tokio::join!(get(&env, &url, &[]), async {
            while web.seen().is_empty() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            let since = Instant::now();
            if is_app_off {
                withdraw(&env, &other, Withdrawal::App, web.port).await;
            } else {
                revoke(&other, "http", Some(PUBLIC)).await;
            }
            since
        });

        assert_eq!(line, "err:denied:", "app off: {is_app_off}");
        assert!(since.elapsed() < PROMPT, "app off: {is_app_off}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_database_an_answer_that_is_still_arriving_ends() {
    let web = Web::start().await;
    let (env, _dir) = ready(&web).await;
    let _rights = leased(&env).await;
    let url = web.url(OWN, "/drip");
    let asked = get(&env, &url, &[]);
    let lost = async {
        while web.seen().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        env.cloud.db.close().await;
        Instant::now()
    };

    let (line, since) = tokio::join!(asked, lost);

    assert!(line.starts_with("err:"), "{line}");
    assert!(since.elapsed() < PROMPT, "{:?}", since.elapsed());
}

pub async fn leased(env: &Env) -> Rights {
    let rights = env.cloud.rights();
    while rights.leased_revision().is_none() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    rights
}

async fn kept_open(web: &Web, env: &Env) {
    let line = get(env, &web.url(OWN, "/stay"), &[]).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!((line.as_str(), web.dropped()), ("ok:200|hello", 0));
}

pub async fn is_closed_in_time(web: &Web) -> bool {
    let started = Instant::now();
    while web.dropped() == 0 && started.elapsed() < PROMPT {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    web.dropped() == 1
}

#[tokio::test(flavor = "multi_thread")]
async fn withdrawing_closes_the_connection_that_was_kept() {
    for what in [Withdrawal::Right, Withdrawal::Entry, Withdrawal::App] {
        let web = Web::start().await;
        let (env, dir) = ready(&web).await;
        let other = elsewhere(&env, &dir).await;
        let _rights = leased(&env).await;
        kept_open(&web, &env).await;

        withdraw(&env, &other, what, web.port).await;

        assert!(is_closed_in_time(&web).await, "{what:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_no_longer_knows_the_rights_closes_what_it_kept() {
    let web = Web::start().await;
    let (env, _dir) = ready(&web).await;
    let rights = leased(&env).await;
    kept_open(&web, &env).await;

    drop(rights);

    assert!(is_closed_in_time(&web).await);
}
