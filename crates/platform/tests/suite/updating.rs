use acloud_apps::{
    ComponentArtifact, ComponentInstall, ComponentStaging, Cutover, Generation, RequestedCapability,
};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_rights::FREE_INTERFACES;
use acloud_runtime::{Artifact, Digest, GenerationId, GenerationSpec, PluginId};
use bytes::Bytes;
use serde_json::Value;

use crate::guest::guest;
use crate::harness::{Env, SCOPE};
use crate::manifest::EXPORTS;
use crate::staging::brought;

const NEXT: &str = "2.0.0";

fn listed<'a>(manifest: &'a Value, place: &str) -> impl Iterator<Item = &'a str> {
    let found = manifest.pointer(place).and_then(Value::as_array);
    found.into_iter().flatten().filter_map(Value::as_str)
}

fn asked(manifest: &Value) -> Vec<RequestedCapability<'_>> {
    let scopes = listed(manifest, "/capabilities/scopes");
    let scopes = scopes.filter(|scope| !FREE_INTERFACES.contains(scope));
    let scopes = scopes.map(|capability| RequestedCapability {
        capability,
        resource: None,
    });
    let hosts = listed(manifest, "/capabilities/http").map(|host| RequestedCapability {
        capability: "http",
        resource: Some(host),
    });
    scopes.chain(hosts).collect()
}

pub async fn update(env: &mut Env, plugin: &str, manifest: &Value) {
    let digest = blake3::hash(&[guest(), NEXT.as_bytes()].concat())
        .to_hex()
        .to_string();
    let blob = blake3::hash(guest()).to_hex().to_string();
    let authority = format!("authority-{plugin}");
    let files = brought(&env.cloud, plugin, NEXT).await;
    let capabilities = asked(manifest);
    let by = By::System("test");
    let mut c = env.cloud.connection().await.unwrap();
    let standing = acloud_apps::standing(&mut c, SCOPE).await.unwrap();
    drop(c);
    let install = ComponentInstall {
        scope: SCOPE,
        staging: ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: plugin,
                version: NEXT,
                digest: &digest,
                blob_hash: &blob,
                authority: &authority,
            },
            manifest,
            imports: &[],
            exports: &EXPORTS.map(str::to_owned),
            migrations: &[],
            files: &files,
            registry_id: None,
            author: None,
        },
        capabilities: &capabilities,
        connections: &[],
        subscriptions: None,
        artwork: None,
        page: None,
        expected_revision: standing.revision,
        cutover: Cutover::Drain,
        turn_on: true,
    };
    let planned = acloud_apps::plan(&env.cloud.base, &install, &by)
        .await
        .unwrap();
    let (generation, _) = committed(&env.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &by).await
    })
    .await
    .unwrap();
    prepare(env, &generation).await;
}

async fn prepare(env: &mut Env, generation: &Generation) {
    let artifacts = generation.graph.order.iter().map(|member| Artifact {
        plugin: PluginId::new(member.plugin.as_str()),
        digest: Digest::new(member.digest.as_str()),
        bytes: Bytes::from_static(guest()),
    });
    let next = GenerationSpec {
        id: GenerationId::numbered(generation.generation, 0),
        artifacts: artifacts.collect(),
        edges: Vec::new(),
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: Vec::new(),
    };
    env.runtime.prepare(next).await.unwrap();
    env.generation = generation.generation;
}
