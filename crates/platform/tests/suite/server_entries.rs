use std::time::Duration;

use acloud_apps::ArtifactRef;
use acloud_core::testing::holds::{audit_details, drop_server, hold_audit, hold_server};
use acloud_platform::Outbound;
use acloud_platform::{ApprovedServer, purge_app, servers};
use acloud_rights::Error as CapabilityError;

use crate::drive::MAIN;
use crate::guest::guest;
use crate::harness::{Env, NOTES, OTHER, activate};
use crate::manifest::manifest;
use crate::servers::{VALUE, approve, get, in_my_network, inside, step};
use crate::staging::stage;
use crate::web::{OWN, Web};

const SECOND: &str = "mirror.example.test";
const AUTHORITY: &str =
    "-----BEGIN CERTIFICATE-----\nnot read before a connection\n-----END CERTIFICATE-----";

fn server(need: &str, host: &str, port: u16) -> ApprovedServer {
    ApprovedServer {
        need: need.into(),
        host: host.into(),
        port: i32::from(port),
        in_network: false,
        ca: None,
    }
}

fn entering(
    env: &Env,
    server: ApprovedServer,
) -> tokio::task::JoinHandle<Result<(), CapabilityError>> {
    let (capabilities, cloud, ada) = (env.capabilities.clone(), env.cloud.clone(), env.ada);
    tokio::spawn(async move {
        capabilities
            .servers
            .approve((MAIN, NOTES), &server, &cloud.by(ada))
            .await
    })
}

async fn a_moment() {
    tokio::time::sleep(Duration::from_millis(500)).await;
}

async fn hosts(env: &Env) -> Vec<String> {
    let found = servers::approved(&mut env.cloud.db.acquire().await.unwrap(), (MAIN, NOTES)).await;
    found.unwrap().into_iter().map(|entry| entry.host).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn allowing_a_server_removed_meanwhile_brings_nothing_back() {
    let env = Env::new().await;
    approve(&env, &server("requests", OWN, 443)).await;
    let mut removal = hold_server(&env.cloud.db, NOTES, OWN).await.unwrap();

    let (capabilities, cloud, ada) = (env.capabilities.clone(), env.cloud.clone(), env.ada);
    let allowing = tokio::spawn(async move {
        capabilities
            .servers
            .allow_in_network((MAIN, NOTES), (OWN, 443), &cloud.by(ada))
            .await
    });
    a_moment().await;
    drop_server(&mut removal, NOTES, OWN).await.unwrap();
    removal.commit().await.unwrap();

    assert!(allowing.await.unwrap().is_err());
    assert!(hosts(&env).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_entries_at_once_leave_one_for_a_single_need() {
    let env = Env::new().await;
    let audit = hold_audit(&env.cloud.db).await.unwrap();

    let first = entering(&env, server("mirror", OWN, 443));
    let second = entering(&env, server("mirror", SECOND, 443));
    a_moment().await;
    audit.commit().await.unwrap();

    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    assert_eq!(hosts(&env).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_the_data_of_a_removed_app_leaves_no_entry() {
    let env = Env::new().await;
    approve(&env, &server("requests", OWN, 443)).await;
    assert!(
        purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.ada))
            .await
            .is_err()
    );
    env.remove(NOTES).await;

    purge_app(&env.cloud, &env.sql, NOTES, &env.cloud.by(env.ada))
        .await
        .unwrap();

    assert!(hosts(&env).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_entered_again_is_refused_and_keeps_its_authority() {
    let env = Env::new().await;
    let entered = ApprovedServer {
        in_network: true,
        ca: Some(AUTHORITY.into()),
        ..server("requests", OWN, 443)
    };
    approve(&env, &entered).await;

    let again = entering(&env, server("requests", OWN, 443)).await.unwrap();

    assert!(
        matches!(&again, Err(CapabilityError::Invalid(said)) if said.contains("already entered")),
        "{again:?}"
    );
    let kept = servers::approved(&mut env.cloud.db.acquire().await.unwrap(), (MAIN, NOTES)).await;
    assert_eq!(kept.unwrap(), [entered]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_audit_keeps_a_fingerprint_of_the_authority_and_not_the_authority() {
    let env = Env::new().await;
    let entered = ApprovedServer {
        ca: Some(AUTHORITY.into()),
        ..server("requests", OWN, 443)
    };

    approve(&env, &entered).await;
    env.capabilities
        .servers
        .allow_in_network((MAIN, NOTES), (OWN, 443), &env.cloud.by(env.ada))
        .await
        .unwrap();

    let lines = audit_details(&env.cloud.db, "component.server.approve").await;
    let fingerprint = blake3::hash(AUTHORITY.as_bytes()).to_hex().to_string();
    for line in lines.unwrap() {
        assert!(line.contains(&fingerprint), "{line}");
        assert!(!line.contains("CERTIFICATE"), "{line}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn how_many_servers_a_need_takes_is_read_from_the_active_version() {
    let env = Env::new().await;
    let mut wider = manifest();
    wider["servers"]["mirror"]["many"] = true.into();
    let newer = stage(&env.cloud, NOTES, "2.0.0", &wider).await.unwrap();
    let digest = blake3::hash(guest()).to_hex().to_string();
    let other = ArtifactRef::new(OTHER, digest);
    activate(&env.cloud, &[newer, other]).await;

    approve(&env, &server("mirror", OWN, 443)).await;
    approve(&env, &server("mirror", SECOND, 443)).await;

    assert_eq!(hosts(&env).await.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_is_bound_to_the_host_and_the_port_of_its_server() {
    let (web, env) = in_my_network().await;
    let own = ApprovedServer {
        in_network: true,
        ..server("requests", OWN, web.port)
    };
    approve(&env, &own).await;
    let beside = format!("{OWN}:{}", web.port);

    let bare = step(&env, &["secret-set", "key", VALUE, OWN]).await;
    let bound = step(&env, &["secret-set", "key", VALUE, &beside]).await;
    let sent = get(&env, &web.url(OWN, "/"), &["authorization=bearer:key"]).await;
    env.capabilities
        .servers
        .remove(
            (MAIN, NOTES),
            (OWN, i32::from(web.port)),
            &env.cloud.by(env.ada),
        )
        .await
        .unwrap();
    let forgotten = step(&env, &["secret-is-set", "key"]).await;

    assert!(bare.starts_with("err:invalid"), "{bare}");
    assert_eq!([bound.as_str(), &sent], ["ok:", "ok:200|hello"]);
    assert_eq!(forgotten, "ok:false");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_to_another_port_of_the_host_drops_the_authorization() {
    let (web, other) = (Web::start().await, Web::start().await);
    let outbound = Outbound {
        trusted_roots: [web.outbound().trusted_roots, other.outbound().trusted_roots].concat(),
        ..inside(&web)
    };
    let env = Env::with_outbound(outbound).await;
    for port in [web.port, other.port] {
        let entry = ApprovedServer {
            in_network: true,
            ..server("requests", OWN, port)
        };
        approve(&env, &entry).await;
    }

    let away = format!("/redirect?{}", other.url(OWN, "/"));
    let line = get(
        &env,
        &web.url(OWN, &away),
        &["authorization=plain:Basic abc"],
    )
    .await;

    assert_eq!(line, "ok:200|hello");
    assert!(!other.seen()[0].head.contains("authorization"));
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_answers_of_one_app_share_a_bound_of_memory() {
    let web = Web::start().await;
    let outbound = Outbound {
        held_per_app: 3000,
        ..inside(&web)
    };
    let env = Env::with_outbound(outbound).await;
    let entry = ApprovedServer {
        in_network: true,
        ..server("requests", OWN, web.port)
    };
    approve(&env, &entry).await;
    let url = web.url(OWN, "/held");

    let (first, second) = tokio::join!(get(&env, &url, &[]), get(&env, &url, &[]));
    let after = get(&env, &url, &[]).await;

    let lines = [first, second];
    let refused = lines.iter().filter(|line| line.starts_with("err:limit"));
    assert_eq!(refused.count(), 1, "{lines:?}");
    assert!(after.starts_with("ok:200|blob"), "{after}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_audit_names_the_server_another_one_took_the_place_of() {
    let env = Env::new().await;
    approve(&env, &server("mirror", OWN, 443)).await;
    approve(&env, &server("mirror", SECOND, 443)).await;

    let lines = audit_details(&env.cloud.db, "component.server.approve").await;
    let naming = lines.unwrap().into_iter().filter(|line| {
        line.contains("replaced") && line.contains(&format!("{OWN}:443")) && line.contains(SECOND)
    });
    assert_eq!(naming.count(), 1);
}
