use std::collections::BTreeSet;

use acloud_apps::management::{Owned, Withdraw, adopt, hand_back, stop};
use acloud_apps::{
    Change, ComponentEdge, ComponentError, ComponentGrant, ComponentSubscription, Trust,
};
use acloud_core::Cloud;
use acloud_core::iam::{By, Client};
use acloud_core::testing::committed;
use acloud_people::managers::{Ability, ManagerKey, NewKey, make_key, open_key};
use acloud_platform::{ApprovedServer, NewSecret};
use acloud_rights::Error as CapabilityError;

use crate::drive::MAIN;
use crate::harness::{Env, NOTES, SCOPE};
use crate::servers::VALUE;
use crate::widening_versions::{CONFIG, WIDE, heard, installed, today, wider_versions};

const WRITES: [Ability; 3] = [Ability::ReadApps, Ability::WriteApps, Ability::WriteSources];

pub async fn key(env: &Env, abilities: &[Ability]) -> ManagerKey {
    let new = NewKey {
        manager: "terraform-prod".to_owned(),
        name: "ci".to_owned(),
        abilities: abilities.iter().copied().collect::<BTreeSet<_>>(),
        networks: Vec::new(),
        apps: Vec::new(),
        takes_over: true,
        days: 30,
    };
    let by = env.cloud.by(env.ada);
    let made = committed(&env.cloud, async |tx| make_key(tx, &new, &by).await).await;
    let (_, secret) = made.unwrap();
    let opened = committed(&env.cloud, async |tx| {
        open_key(tx, &secret, "192.0.2.7").await
    })
    .await;
    opened.unwrap().on("office").unwrap()
}

pub fn by_key<'a>(cloud: &'a Cloud, key: &ManagerKey) -> By<'a> {
    By::Manager(&cloud.iam, key.clone(), Client::default())
}

fn code(refused: Option<Box<acloud_base::Refused>>) -> String {
    refused.map_or_else(|| "something else".to_owned(), |one| one.code.to_owned())
}

pub fn of_app(outcome: Result<(), ComponentError>) -> String {
    match outcome {
        Ok(()) => "let through".to_owned(),
        Err(error) => error
            .refused()
            .map_or_else(|| error.to_string(), |one| code(Some(Box::new(one)))),
    }
}

fn of_platform(outcome: Result<(), CapabilityError>) -> String {
    match outcome {
        Ok(()) => "let through".to_owned(),
        Err(CapabilityError::Refused(one)) => code(Some(one)),
        Err(other) => other.to_string(),
    }
}

pub async fn digest_of(cloud: &Cloud, app: &str) -> String {
    let mut c = cloud.connection().await.unwrap();
    let (_, graph) = acloud_apps::current(&mut c, SCOPE).await.unwrap();
    let mut members = graph.unwrap().order.into_iter();
    let found = members.find(|member| member.plugin == app);
    found.unwrap().digest
}

pub async fn started() -> (Env, ManagerKey) {
    let env = Env::new().await;
    let system = By::System("test");
    committed(&env.cloud, async |tx| {
        let whom = Trust::Authority("authority-wide");
        acloud_apps::trust(tx, whom, true, &system).await
    })
    .await
    .unwrap();
    installed(&env.cloud, &today("Read"), &system)
        .await
        .unwrap();
    let writes = key(&env, &WRITES).await;
    for app in [WIDE, NOTES] {
        let by = by_key(&env.cloud, &writes);
        committed(&env.cloud, async |tx| adopt(tx, Owned::App(app), &by).await)
            .await
            .unwrap();
    }
    (env, writes)
}

async fn permitted(env: &Env, by: &By<'_>) -> Vec<(&'static str, String)> {
    let artifact = acloud_apps::ArtifactRef::new(NOTES, digest_of(&env.cloud, NOTES).await);
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "http",
        resource: Some("ungranted.example.test"),
    };
    let edge = ComponentEdge {
        consumer: NOTES.to_owned(),
        consumer_digest: artifact.digest.clone(),
        interface: "a:b/c@1.0.0".to_owned(),
        provider: WIDE.to_owned(),
        provider_digest: "d".to_owned(),
    };
    let event = ComponentSubscription {
        consumer: NOTES.to_owned(),
        ..heard(&artifact.digest, ("platform", "file.changed"))
    };
    let permit = async |change: Change<'_>| {
        of_app(
            committed(&env.cloud, async |tx| {
                acloud_apps::permit(tx, SCOPE, change, by).await
            })
            .await,
        )
    };
    let hear = committed(&env.cloud, async |tx| {
        acloud_apps::hear(tx, SCOPE, &event, by).await
    });
    let trust = committed(&env.cloud, async |tx| {
        acloud_apps::trust(tx, Trust::Authority("stranger"), true, by).await
    });
    vec![
        (
            "a permission by hand",
            permit(Change::Grant(grant, &artifact.digest)).await,
        ),
        ("a connection", permit(Change::Connect(&edge)).await),
        ("an event by hand", of_app(hear.await)),
        ("trust in a signing key", of_app(trust.await)),
    ]
}

async fn reaching_out(env: &Env, by: &By<'_>) -> Vec<(&'static str, String)> {
    let (host, app) = (&env.capabilities, (MAIN, NOTES));
    let server = |name: &str| ApprovedServer {
        need: "requests".into(),
        host: name.into(),
        port: 443,
        in_network: false,
        ca: None,
    };
    let approves = key(env, &[Ability::WriteApps, Ability::ApproveApps]).await;
    let approving = by_key(&env.cloud, &approves);
    let known = server("known.example.test");
    host.servers.approve(app, &known, &approving).await.unwrap();
    let new = NewSecret {
        value: VALUE.to_owned(),
        host: "api.example.test".to_owned(),
    };
    let added = host
        .servers
        .approve(app, &server("new.example.test"), by)
        .await;
    let inside = host
        .servers
        .allow_in_network(app, ("known.example.test", 443), by)
        .await;
    let secret = host
        .secrets
        .administer((MAIN, NOTES, "key"), Some(&new), by)
        .await;
    vec![
        ("a server", of_platform(added)),
        ("the own network", of_platform(inside)),
        ("a secret for an address", of_platform(secret)),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_that_only_writes_widens_nothing() {
    let (env, writes) = started().await;
    let by = by_key(&env.cloud, &writes);

    installed(&env.cloud, &today("Look"), &by).await.unwrap();
    let mut tried = Vec::new();
    for (what, next) in wider_versions() {
        tried.push((what, of_app(installed(&env.cloud, &next, &by).await)));
    }
    tried.extend(permitted(&env, &by).await);
    tried.extend(reaching_out(&env, &by).await);

    assert_eq!(tried.len(), 22);
    tried.retain(|(_, answer)| answer != "needs_approval");
    assert!(tried.is_empty(), "{tried:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_gets_no_new_value_and_no_new_server_without_an_approval() {
    let (env, writes) = started().await;
    let (by, ada) = (by_key(&env.cloud, &writes), env.cloud.by(env.ada));
    let write = async |value: &str, host: &str, by: &By<'_>| {
        let new = NewSecret {
            value: value.to_owned(),
            host: host.to_owned(),
        };
        let name = (MAIN, NOTES, "key");
        of_platform(
            env.capabilities
                .secrets
                .administer(name, Some(&new), by)
                .await,
        )
    };

    let set = async |host: &str, by: &By<'_>| write(VALUE, host, by).await;

    assert_eq!(set("api.example.test", &ada).await, "managed");
    let approves = key(&env, &[Ability::WriteApps, Ability::ApproveApps]).await;
    let approving = by_key(&env.cloud, &approves);
    assert_eq!(set("api.example.test", &approving).await, "let through");
    assert_eq!(set("api.example.test", &by).await, "needs_approval");
    assert_eq!(set("other.example.test", &by).await, "needs_approval");
    let other = format!("{VALUE}-other");
    let host = "api.example.test";
    assert_eq!(write(&other, host, &by).await, "needs_approval");
    assert_eq!(write(&other, host, &approving).await, "let through");
    assert_eq!(write(&other, host, &by).await, "needs_approval");
    assert_eq!(set(host, &by).await, "needs_approval");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stored_value_is_compared_as_often_as_one_likes_and_wrong_ones_ten_times() {
    let (env, writes) = started().await;
    let approves = key(&env, &[Ability::WriteApps, Ability::ApproveApps]).await;
    let (by, approving) = (by_key(&env.cloud, &writes), by_key(&env.cloud, &approves));
    let secrets = &env.capabilities.secrets;
    let new = |value: &str| NewSecret {
        value: value.to_owned(),
        host: "api.example.test".to_owned(),
    };
    let (right, wrong) = (new(VALUE), new("test-only-wrong"));
    let kept = secrets.administer((MAIN, NOTES, "key"), Some(&right), &approving);
    kept.await.unwrap();
    let is_stored = async |name: &str, value: &NewSecret, by: &By<'_>| {
        secrets.is_stored((MAIN, NOTES, name), value, by).await
    };

    for _ in 0..100 {
        assert!(is_stored("key", &right, &by).await.unwrap());
    }
    for _ in 0..10 {
        assert!(!is_stored("key", &wrong, &by).await.unwrap());
    }
    for value in [&right, &wrong] {
        let refused = is_stored("key", value, &by).await;
        assert!(matches!(refused, Err(acloud_base::Error::Throttled)));
    }
    assert!(!is_stored("another", &wrong, &by).await.unwrap());
    assert!(is_stored("key", &right, &approving).await.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_administrator_withdrew_comes_back_only_with_a_new_approval() {
    let (env, writes) = started().await;
    let (by, ada) = (by_key(&env.cloud, &writes), env.cloud.by(env.ada));
    let digest = digest_of(&env.cloud, WIDE).await;
    let event = heard(&digest, ("platform", "file.changed"));
    let grant = ComponentGrant {
        plugin: WIDE,
        capability: CONFIG,
        resource: None,
    };
    for withdraw in [Withdraw::Event(&event), Withdraw::Permission(grant)] {
        committed(&env.cloud, async |tx| {
            stop(tx, withdraw, "a test", &ada).await
        })
        .await
        .unwrap();
        assert_eq!(
            of_app(installed(&env.cloud, &today("Look"), &by).await),
            "withdrawn"
        );
        committed(&env.cloud, async |tx| hand_back(tx, WIDE, &ada).await)
            .await
            .unwrap();
        assert_eq!(
            of_app(installed(&env.cloud, &today("Look"), &by).await),
            "needs_approval"
        );
        let approves = key(&env, &[Ability::WriteApps, Ability::ApproveApps]).await;
        let approving = by_key(&env.cloud, &approves);
        installed(&env.cloud, &today("See"), &approving)
            .await
            .unwrap();
        installed(&env.cloud, &today("Read"), &by).await.unwrap();
    }
}
