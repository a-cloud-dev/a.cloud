use std::time::Duration;

use acloud_apps::{Change, ComponentGrant};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::testing::plugin_secrets;
use acloud_platform::ApprovedServer;
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Identity;

use crate::harness::{Env, NOTES, OTHER, SCOPE, user};
use crate::manifest::manifest;
use crate::updating::update;

pub const VALUE: &str = "correct horse battery";
pub const PLACE: &str = "mailbox@imap.example.test:993";
pub const AT: (&str, &str, u16) = ("mailbox", "imap.example.test", 993);
const SYSTEM: By<'static> = By::System("test");

const KEEPING: (&str, Option<&str>) = ("acloud:platform/secrets", None);

const fn any(port: &str) -> (&str, Option<&str>) {
    ("outbound-any", Some(port))
}

async fn permitted(env: &Env, is_allowed: bool, (capability, resource): (&str, Option<&str>)) {
    let grant = ComponentGrant {
        plugin: NOTES,
        capability,
        resource,
    };
    let digest = blake3::hash(crate::guest::guest()).to_hex().to_string();
    let change = if is_allowed {
        Change::Grant(grant, &digest)
    } else {
        Change::Revoke(grant)
    };
    committed(&env.cloud, async |tx| {
        acloud_apps::permit(tx, SCOPE, change, &SYSTEM).await
    })
    .await
    .unwrap();
}

pub async fn connecting() -> Env {
    let env = Env::new().await;
    permitted(&env, true, KEEPING).await;
    permitted(&env, true, any("993")).await;
    env
}

pub async fn opened(env: &Env, name: &str, at: (&str, &str, u16)) -> Option<String> {
    let secrets = &env.capabilities.secrets;
    let found = secrets
        .for_connection(SCOPE, ("main", NOTES, name), at)
        .await;
    match found {
        Ok(key) => key.map(|key| key.secret.reveal().to_owned()),
        Err(CapabilityError::Denied) => Some("denied".to_owned()),
        Err(error) => panic!("{error}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_bound_to_the_way_the_name_and_the_port_of_a_connection() {
    let env = connecting().await;

    let kept = env
        .as_user(
            env.ada,
            &["secret-set", "box", VALUE, "mailbox@IMAP.Example.test.:993"],
        )
        .await;

    assert_eq!(kept, "ok:");
    let rows = plugin_secrets::secret_rows(&env.cloud.db).await.unwrap();
    assert_eq!(rows[0].1, PLACE);
    assert!(!rows[0].0.contains(VALUE));
    for at in [AT, ("mailbox", "Imap.Example.Test.", 993)] {
        assert_eq!(opened(&env, "box", at).await.as_deref(), Some(VALUE));
    }
    for other in [
        ("relay", "imap.example.test", 993),
        ("mailbox", "imap.example.test", 587),
        ("mailbox", "evil.example.test", 993),
        ("mailbox", "imap.example.test.evil.test", 993),
    ] {
        assert_eq!(opened(&env, "box", other).await, None, "{other:?}");
    }
    assert_eq!(opened(&env, "other", AT).await, None);
    let secrets = &env.capabilities.secrets;
    for (tenant, plugin) in [("main", OTHER), ("acme", NOTES)] {
        let found = secrets
            .for_connection(SCOPE, (tenant, plugin, "box"), AT)
            .await;
        assert!(found.unwrap().is_none(), "{tenant} {plugin}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_kept_only_for_a_connection_the_administrator_allowed() {
    let env = connecting().await;
    permitted(&env, true, ("outbound", Some("*.relay.test:25"))).await;

    for refused in [
        "imap.example.test:993",
        "mailbox@imap.example.test",
        "mailbox@imap.example.test:587",
        "mailbox@imap.example.test:25",
        "relay@imap.example.test:993",
        "relay@imap.example.test:25",
        "relay@relay.test:25",
        "mailbox@192.0.2.1:993",
        "mailbox@*.example.test:993",
        "unknown@imap.example.test:993",
    ] {
        let asked = ["secret-set", "box", VALUE, refused];
        let line = env.as_user(env.ada, &asked).await;
        assert!(line.starts_with("err:invalid:"), "{refused} {line}");
        assert!(!line.contains(VALUE));
    }
    let relay = ["secret-set", "box", VALUE, "relay@mx.relay.test:25"];
    assert_eq!(env.as_user(env.ada, &relay).await, "ok:");

    permitted(&env, false, any("993")).await;
    let after = ["secret-set", "box", VALUE, PLACE];
    let after = env.as_user(env.ada, &after).await;
    assert!(after.starts_with("err:invalid:"), "{after}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_of_a_connection_is_never_sent_with_a_request() {
    let env = connecting().await;
    env.done(env.ada, &["secret-set", "key", VALUE, PLACE])
        .await;

    for address in [
        "https://api.example.test/",
        "https://mailbox@api.example.test/",
    ] {
        let asked = ["http", "get", address, "", "0", "authorization=bearer:key"];
        let line = env.as_user(env.ada, &asked).await;
        assert!(line.starts_with("err:"), "{line}");
        assert!(!line.contains(VALUE));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_an_entered_server_leaves_the_keys_of_connections() {
    let env = connecting().await;
    env.done(env.ada, &["secret-set", "box", VALUE, PLACE])
        .await;
    let entered = ApprovedServer {
        need: "requests".to_owned(),
        host: "tracker.example.test".to_owned(),
        port: 443,
        in_network: false,
        ca: None,
    };
    let (at, by) = (("main", NOTES), env.cloud.by(env.ada));
    let servers = &env.capabilities.servers;

    servers.approve(at, &entered, &by).await.unwrap();
    let removed = servers.remove(at, ("tracker.example.test", 443), &by);
    removed.await.unwrap();

    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_of_a_person_rests_and_goes_with_the_account() {
    let env = connecting().await;
    let bob = env.bob;
    env.done(bob, &["secret-set-mine", "box:bob", VALUE, PLACE])
        .await;
    env.done(env.ada, &["secret-set-mine", "box:ada", VALUE, PLACE])
        .await;
    env.done(env.ada, &["secret-set", "box:all", VALUE, PLACE])
        .await;
    assert_eq!(opened(&env, "box:bob", AT).await.as_deref(), Some(VALUE));

    let users = &env.cloud.users;
    users.set_disabled(&SYSTEM, bob, true).await.unwrap();
    assert_eq!(opened(&env, "box:bob", AT).await, None);
    users.set_disabled(&SYSTEM, bob, false).await.unwrap();
    assert_eq!(opened(&env, "box:bob", AT).await.as_deref(), Some(VALUE));
    acloud_core::testing::leaving::remove_and_erase(users, bob)
        .await
        .unwrap();

    let left = plugin_secrets::secret_rows(&env.cloud.db).await.unwrap();
    assert_eq!(left.len(), 2);
    for name in ["box:ada", "box:all"] {
        assert_eq!(opened(&env, name, AT).await.as_deref(), Some(VALUE));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_person_keeps_a_key_of_a_person_and_only_for_a_server() {
    let env = connecting().await;
    let steps: &[&[&str]] = &[&["secret-set-mine", "box", VALUE, PLACE]];
    let mut call = env.invocation(NOTES, env.ada, "main", steps);
    call.caller.identity = Identity::Service(NOTES.into());

    let by_itself = env.call(call, Duration::from_secs(30)).await.unwrap();
    let signing = ["secret-set-mine", "ticket_key", VALUE, ""];
    let signing = env.as_user(env.ada, &signing).await;

    assert_eq!(by_itself, ["err:denied:"]);
    assert!(signing.starts_with("err:invalid:"), "{signing}");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_person_cannot_use_up_the_room_of_the_others() {
    let env = connecting().await;
    let carol = user(&env.cloud, "carol", "Carol", false).await;
    let bound = [env.ada, env.bob];
    plugin_secrets::fill_secrets(&env.cloud.db, NOTES, (PLACE, Some(env.bob)), 19)
        .await
        .unwrap();
    plugin_secrets::fill_secrets(&env.cloud.db, NOTES, (PLACE, None), 199)
        .await
        .unwrap();
    let mine = |name: &'static str| ["secret-set-mine", name, VALUE, PLACE];
    let ours = |name: &'static str| ["secret-set", name, VALUE, PLACE];

    assert_eq!(env.as_user(env.bob, &mine("last")).await, "ok:");
    let more = env.as_user(env.bob, &mine("more")).await;
    assert!(more.starts_with("err:limit:"), "{more}");
    assert_eq!(env.as_user(env.bob, &mine("last")).await, "ok:");
    assert_eq!(env.as_user(carol, &mine("first")).await, "ok:");
    assert_eq!(env.as_user(bound[0], &ours("shared")).await, "ok:");
    let more = env.as_user(bound[0], &ours("another")).await;
    assert!(more.starts_with("err:limit:"), "{more}");

    let begin: &[&str] = &["begin"];
    let names: Vec<String> = (0..21).map(|number| format!("t{number}")).collect();
    let mut steps = vec![begin.to_vec()];
    steps.extend(
        names
            .iter()
            .map(|name| vec!["secret-set-mine", name, VALUE, PLACE]),
    );
    let steps: Vec<&[&str]> = steps.iter().map(Vec::as_slice).collect();
    let lines = env.run(NOTES, env.ada, "main", &steps).await;
    assert_eq!(lines[20], "ok:");
    assert!(lines[21].starts_with("err:limit:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_rests_while_the_app_may_not_keep_keys() {
    let env = connecting().await;
    env.done(env.ada, &["secret-set", "box", VALUE, PLACE])
        .await;
    assert!(opened(&env, "box", AT).await.is_some());

    permitted(&env, false, KEEPING).await;
    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some("denied"));

    permitted(&env, true, KEEPING).await;
    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_of_a_connection_rests_after_an_update_that_no_longer_asks_to_keep_keys() {
    let mut env = connecting().await;
    env.done(env.ada, &["secret-set", "box", VALUE, PLACE])
        .await;
    let mut without = manifest();
    let scopes = without["capabilities"]["scopes"].as_array_mut().unwrap();
    scopes.retain(|scope| scope != KEEPING.0);

    update(&mut env, NOTES, &without).await;

    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some("denied"));
    let kept = plugin_secrets::secret_rows(&env.cloud.db).await.unwrap();
    assert_eq!(kept.len(), 1);
}
