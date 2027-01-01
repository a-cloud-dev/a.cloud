use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::plugin_work::{waiting_work, work_errors};
use acloud_platform::{NewJob, WorkQueue};
use acloud_rights::resources::Resources;
use acloud_rights::{Call as Invocation, Principal};
use serde_json::{Value, json};

use super::fixtures::Fixture;
use super::world::{self, World};
use crate::support;

pub(super) const BUSY: &str = "worker-busy";
const LISTENER: &str = "worker-listener";
const CALLER: &str = "worker-caller";
const VAULT: &str = "worker-vault";
const VAULT_INTERFACE: &str = "vendor:worker/vault@1.0.0";

pub(super) const ONE_JOB: &str = "[[jobs]]\nname = \"run\"\n";
const HEARS_REMOVALS: &str =
    "[[subscriptions]]\nsource = \"platform\"\nname = \"person.removed\"\n";
const KEEPS_PAGES: &str = "[capabilities]\nscopes = [\"acloud:platform/identity\", \
    \"acloud:platform/authorization\"]\n[[resources]]\nkind = \"page\"\nactions = [\"read\"]\nto_see = \"read\"\n";

pub(super) async fn install(world: &World, id: &str, fixture: Fixture, sections: &str) -> String {
    let package = world::package(id, "1.0.0", fixture, sections, &[]);
    let (status, body) = world.submit(id, "1.0.0", &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{id}/component-desired");
    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    acloud_plugins::sha256_hex(&package)
}

pub(super) async fn activate(world: &World, members: &[(&str, &str)]) -> (u16, String) {
    let artifacts: Vec<Value> = members
        .iter()
        .map(|(plugin, digest)| json!({ "plugin": plugin, "digest": digest }))
        .collect();
    let body = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await
}

async fn hear_removals(world: &World, digest: &str, approved: bool) {
    let body = json!({
        "consumer": LISTENER, "consumerDigest": digest,
        "source": "platform", "name": "person.removed", "approved": approved,
    });
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/subscriptions", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn invocation(world: &World, plugin: &str, digest: &str, principal: Principal) -> Invocation {
    let generation = world.status().await["active"]["generation"]
        .as_i64()
        .expect("an active generation");
    Invocation {
        scope: "default".into(),
        generation,
        plugin: plugin.into(),
        digest: digest.into(),
        tenant: "default".into(),
        principal,
        agent_key: None,
        is_unattended: false,
    }
}

pub(super) async fn enqueue(world: &World, plugin: &str, digest: &str, input: &str, count: usize) {
    let jobs = vec![None; count];
    enqueue_keyed(world, (plugin, digest), input, &jobs).await;
}

pub(super) async fn enqueue_keyed(
    world: &World,
    (plugin, digest): (&str, &str),
    input: &str,
    keys: &[Option<&str>],
) {
    let cloud = world.app.resolve::<Cloud>().await;
    let queue = WorkQueue::new(cloud.db.clone());
    let service = Principal::Service(plugin.to_owned());
    let invocation = invocation(world, plugin, digest, service).await;
    let mut effects = Vec::new();
    for key in keys {
        let job = NewJob {
            name: "run".into(),
            input: input.to_owned(),
            run_at: None,
            key: key.map(str::to_owned),
        };
        effects.push(queue.job(&invocation, job).await.expect("job"));
    }
    queue.apply(&invocation, &effects).await.expect("enqueue");
}

async fn tick(world: &World) {
    world.app.tick("plugin-work").await.expect("the tick");
}

pub(super) async fn errors_within(
    world: &World,
    plugin: &str,
    count: usize,
    limit: Duration,
) -> Vec<String> {
    let cloud = world.app.resolve::<Cloud>().await;
    let failed = async {
        loop {
            tick(world).await;
            let errors = work_errors(&cloud.db, plugin).await.expect("errors");
            if errors.len() >= count {
                return errors;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(limit, failed)
        .await
        .expect("the handler answers in time")
}

async fn remove_somebody(world: &World, name: &str) {
    let account = support::member(&world.app, name, false).await;
    let cloud = world.app.resolve::<Cloud>().await;
    cloud
        .users
        .delete(&acloud_core::iam::By::System("test"), account.user.id)
        .await
        .expect("delete");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
#[ignore = "the store install does not ask to approve subscriptions yet"]
async fn hanging_work_of_one_plugin_does_not_hold_up_another() {
    let world = World::new().await;
    let busy = install(&world, BUSY, Fixture::Hang, ONE_JOB).await;
    let listener = install(&world, LISTENER, Fixture::Hang, HEARS_REMOVALS).await;
    let members = [(BUSY, busy.as_str()), (LISTENER, listener.as_str())];
    let (status, body) = activate(&world, &members).await;
    assert_eq!(status, 302, "{body}");
    hear_removals(&world, &listener, true).await;

    enqueue(&world, BUSY, &busy, "1", 50).await;
    tick(&world).await;
    remove_somebody(&world, "leaving").await;
    let heard = errors_within(&world, LISTENER, 1, Duration::from_secs(2)).await;

    assert_eq!(heard, ["heard person.removed from platform"]);
    let cloud = world.app.resolve::<Cloud>().await;
    assert_eq!(waiting_work(&cloud.db, BUSY).await.expect("work"), 50);

    hear_removals(&world, &listener, false).await;
    assert_eq!(waiting_work(&cloud.db, LISTENER).await.expect("work"), 0);
    remove_somebody(&world, "leaving-too").await;
    tick(&world).await;
    assert_eq!(waiting_work(&cloud.db, LISTENER).await.expect("work"), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_handler_calls_a_peer_only_over_an_approved_connection_and_as_no_person() {
    let world = World::new().await;
    let caller = install(&world, CALLER, Fixture::Caller, ONE_JOB).await;
    let vault = install(&world, VAULT, Fixture::Vault, KEEPS_PAGES).await;
    let members = [(CALLER, caller.as_str()), (VAULT, vault.as_str())];
    let (status, body) = activate(&world, &members).await;
    assert_eq!(status, 422, "without a connection: {body}");
    let edge = ((CALLER, caller.as_str()), (VAULT, vault.as_str()));
    world.approval(edge.0, VAULT_INTERFACE, edge.1, true).await;
    let (status, body) = activate(&world, &members).await;
    assert_eq!(status, 302, "{body}");
    for interface in ["identity", "authorization"] {
        let body = json!({
            "plugin": VAULT, "digest": vault,
            "capability": format!("acloud:platform/{interface}"), "granted": true,
        });
        let (status, body) = world
            .admin_send("PUT", "/admin/plugins/components/grants", body)
            .await;
        assert_eq!(status, 302, "{body}");
    }
    let cloud = world.app.resolve::<Cloud>().await;
    let owner = Principal::User(world.member.user.id);
    Resources::new(cloud.known_rights.clone())
        .register(
            &invocation(&world, VAULT, &vault, owner).await,
            "page",
            "diary",
        )
        .await
        .expect("a personal page");

    enqueue(&world, CALLER, &caller, "\"diary\"", 1).await;
    let answered = errors_within(&world, CALLER, 1, Duration::from_secs(10)).await;
    assert_eq!(answered, [format!("{CALLER} read=denied shares=denied")]);

    world.approval(edge.0, VAULT_INTERFACE, edge.1, false).await;
    enqueue(&world, CALLER, &caller, "\"diary\"", 1).await;
    let refused = errors_within(&world, CALLER, 2, Duration::from_secs(10)).await;
    assert!(!refused[1].contains("read="), "{refused:?}");
}
