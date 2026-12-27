use super::recorded::newest;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use std::path::Path;
use std::time::Duration;

use acloud_apps::PluginRegistry;
use acloud_core::Cloud;
use acloud_plugins::{
    RegistryPackageEntry, artwork, build_acpkg, sha256_hex, sign_bytes, verify_component_package,
};
use app::support::Account;
use ed25519_dalek::SigningKey;
use laravel::Application;
use laravel::container::Container;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use serde_json::Value;
use tempfile::TempDir;

use crate::component_http::fixtures::{self, Fixture};
use crate::component_http::parts_outgoing::outward;
use crate::support;

pub const FRONT: &str = "chain-front";
pub const MIDDLE: &str = "chain-middle";
pub const TAIL: &str = "chain-tail";
pub const MIDDLE_INTERFACE: &str = "vendor:chain/middle@1.0.0";
pub const TAIL_INTERFACE: &str = "vendor:chain/tail@1.0.0";
pub type Listed = (PluginRegistry, RegistryPackageEntry);
const SHARED_BY_EVERY_PROCESS: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

pub struct Database {
    pub url: String,
    data: TempDir,
}

pub struct World {
    pub database: Database,
    pub app: Application,
    pub admin: Account,
    pub member: Account,
}

#[derive(Clone)]
pub struct Digests {
    pub front: String,
    pub middle: String,
    pub tail: String,
}

impl Database {
    pub async fn new() -> Self {
        let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
        Self {
            url: support::empty_database(&base).await.expect("database"),
            data: TempDir::new().expect("data directory"),
        }
    }

    pub async fn node(&self, envs: &[(&str, &str)]) -> Application {
        let app = self.builder(envs).create();
        app.boot().await.expect("boot");
        app
    }

    pub fn unreachable() -> Self {
        Self {
            url: "postgres://acloud@127.0.0.1:1/absent".to_owned(),
            data: TempDir::new().expect("data directory"),
        }
    }

    pub fn unbooted(&self) -> Application {
        self.builder(&[]).create()
    }

    pub fn builder(&self, envs: &[(&str, &str)]) -> ApplicationBuilder {
        builder(self.url.clone(), self.data.path(), envs)
    }

    pub fn environment(&self) -> [(&'static str, String); 4] {
        [
            ("DATABASE_URL", self.url.clone()),
            ("DATA_DIR", self.data.path().to_string_lossy().into_owned()),
            ("APP_KEY", SHARED_BY_EVERY_PROCESS.to_owned()),
            ("ACLOUD_TRUST_ZONE_HEADER", "true".to_owned()),
        ]
    }

    pub fn blob_directory(&self) -> std::path::PathBuf {
        self.data.path().join("blobs")
    }

    pub async fn process(&self) -> Application {
        let app = self.unbooted();
        app.boot().await.expect("boot");
        app
    }
}

fn builder(url: String, data: &Path, extra: &[(&str, &str)]) -> ApplicationBuilder {
    let data = data.to_string_lossy().into_owned();
    app::testing::configure_with_component_runtime()
        .with_envs([
            ("ACLOUD_TRUST_ZONE_HEADER", "true"),
            ("DATA_DIR", data.as_str()),
            ("APP_KEY", SHARED_BY_EVERY_PROCESS),
        ])
        .with_envs(extra.iter().copied())
        .with_services(move |services| {
            services.singleton(move |container| open_cloud(container, url.clone()));
            services.singleton(async |_| Ok(outward().await));
        })
}

async fn open_cloud(container: Container, url: String) -> laravel::Result<Cloud> {
    let config = container.config().section::<app::config::CloudConfig>();
    let cluster = container.config().section::<app::config::ClusterConfig>();
    let core = acloud_core::CloudConfig {
        database_url: url,
        data: config.data_dir.clone(),
        max_connections: config.db_max_connections,
        app_key: SHARED_BY_EVERY_PROCESS.to_owned(),
    };
    app::services::open_with(core, None, cluster.event_bus_url.clone()).await
}

impl World {
    pub async fn new() -> Self {
        Self::configured(&[]).await
    }

    pub async fn configured(envs: &[(&str, &str)]) -> Self {
        Self::on(Database::new().await, envs).await
    }

    pub async fn on(database: Database, envs: &[(&str, &str)]) -> Self {
        let app = database.builder(envs).create();
        app.boot().await.expect("boot");
        let admin = support::member(&app, "component-admin", true).await;
        let member = support::member(&app, "component-member", false).await;
        Self {
            database,
            app,
            admin,
            member,
        }
    }

    pub async fn installed() -> (Self, Digests) {
        let world = Self::new().await;
        let digests = Digests {
            front: world.install(FRONT, "1.0.0", Fixture::Front).await,
            middle: world.install(MIDDLE, "1.0.0", Fixture::Middle).await,
            tail: world.install(TAIL, "1.0.0", Fixture::Tail).await,
        };
        (world, digests)
    }

    pub async fn serving() -> (Self, Digests) {
        let (world, digests) = Self::installed().await;
        world.approve_chain(&digests).await;
        let (status, body) = world.activate(&digests).await;
        assert_eq!(status, 302, "{body}");
        (world, digests)
    }

    pub async fn admin_send(&self, method: &str, path: &str, body: Value) -> (u16, String) {
        let request = match method {
            "PUT" => self.app.put(path),
            "POST" => self.app.post(path),
            "DELETE" => self.app.delete(path),
            _ => self.app.get(path),
        };
        let response = request
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(body)
            .await;
        (response.status().as_u16(), response.text())
    }

    pub async fn call(&self, path: &str) -> (u16, String) {
        call(&self.app, &self.member, path).await
    }

    pub async fn audited(&self, action: &str) -> String {
        let written = async {
            loop {
                let events = newest(self, 50).await;
                let found = events.into_iter().find(|event| {
                    event.action == action
                        && event.details.values().any(|value| value.contains("#note"))
                });
                if let Some(event) = found {
                    return event.object_id;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(2), written)
            .await
            .expect("an audit record")
    }

    pub async fn engine(&self, app: &Application, select: &str) -> Value {
        let response = app
            .get(format!("/admin/store?select={select}"))
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .await;
        response.assert_ok();
        response
            .assert_inertia()
            .component("admin/Store")
            .prop("engine")
            .cloned()
            .expect("engine props")
    }

    pub async fn status(&self) -> Value {
        self.engine(&self.app, "").await["runtime"].clone()
    }

    pub async fn revision(&self) -> i64 {
        self.status().await["revision"].as_i64().expect("revision")
    }

    pub async fn install(&self, id: &str, version: &str, fixture: Fixture) -> String {
        self.install_asking(id, version, fixture, "").await
    }

    pub async fn install_asking(
        &self,
        id: &str,
        version: &str,
        fixture: Fixture,
        asks: &str,
    ) -> String {
        let package = package(id, version, fixture, asks, &[]);
        let (status, body) = self.submit(id, version, &package).await;
        assert_eq!(status, 200, "{body}");
        let desired = format!("/admin/plugins/{id}/component-desired");
        let (status, body) = self
            .admin_send("PUT", &desired, json!({ "enabled": true }))
            .await;
        assert_eq!(status, 302, "{body}");
        sha256_hex(&package)
    }

    pub async fn listed(&self, id: &str, version: &str, package: &[u8]) -> Listed {
        let signer = SigningKey::from_bytes(&[seed(id); 32]);
        let url = "https://registry.invalid/component.acpkg";
        let mut entry: RegistryPackageEntry = serde_json::from_value(json!({
            "id": id, "name": id, "version": version, "runtime": "component",
            "downloadUrl": url, "sha256": sha256_hex(package),
            "signatureEd25519": sign_bytes(package, &signer),
        }))
        .expect("registry entry");
        list(&mut entry, package, &signer);
        let name = format!("{id}-{version}-registry");
        let registry = PluginRegistry {
            id: name.clone(),
            name,
            url: url.to_owned(),
            public_key_ed25519: hex::encode(signer.verifying_key().to_bytes()),
            enabled: true,
            etag: String::new(),
            cached_index_json: json!({"packages": [entry]}),
            synced_at: None,
            sync_error: String::new(),
        };
        let cloud = self.app.resolve::<Cloud>().await;
        committed(&cloud, async |tx| {
            acloud_apps::registries::upsert(tx, &registry, &By::System("test")).await
        })
        .await
        .expect("seed registry");
        let trust = format!("/admin/store/registries/{}/component-trust", registry.id);
        let (status, body) = self
            .admin_send("PUT", &trust, json!({ "trusted": true }))
            .await;
        assert_eq!(status, 302, "{body}");
        (registry, entry)
    }

    pub async fn submit(&self, id: &str, version: &str, package: &[u8]) -> (u16, String) {
        let (registry, entry) = self.listed(id, version, package).await;
        let staged =
            app::testing::stage_component(&self.app, &registry, &entry, package.to_vec()).await;
        match staged {
            Ok(()) => (200, String::new()),
            Err(reason) => (422, reason),
        }
    }

    pub async fn approval(
        &self,
        consumer: (&str, &str),
        interface: &str,
        provider: (&str, &str),
        approved: bool,
    ) {
        let edge = json!({
            "consumer": consumer.0, "consumerDigest": consumer.1, "interface": interface,
            "provider": provider.0, "providerDigest": provider.1, "approved": approved,
        });
        let (status, body) = self
            .admin_send("PUT", "/admin/plugins/components/approvals", edge)
            .await;
        assert_eq!(status, 302, "{body}");
    }

    pub async fn approve_chain(&self, digests: &Digests) {
        self.approval(
            (FRONT, &digests.front),
            MIDDLE_INTERFACE,
            (MIDDLE, &digests.middle),
            true,
        )
        .await;
        self.approval(
            (MIDDLE, &digests.middle),
            TAIL_INTERFACE,
            (TAIL, &digests.tail),
            true,
        )
        .await;
    }

    pub async fn activate(&self, digests: &Digests) -> (u16, String) {
        let body = json!({
            "artifacts": artifacts(digests),
            "expectedRevision": self.revision().await,
        });
        self.admin_send("POST", "/admin/plugins/components/activate", body)
            .await
    }

    pub async fn rollback(&self, generation: i64) -> (u16, String) {
        let body = json!({
            "generation": generation,
            "expectedRevision": self.revision().await,
        });
        self.admin_send("POST", "/admin/plugins/components/rollback", body)
            .await
    }
}

pub fn artifacts(digests: &Digests) -> Value {
    json!([
        { "plugin": FRONT, "digest": digests.front },
        { "plugin": MIDDLE, "digest": digests.middle },
        { "plugin": TAIL, "digest": digests.tail },
    ])
}

pub async fn call(app: &Application, account: &Account, path: &str) -> (u16, String) {
    let response = app
        .get(format!("/plugins/{FRONT}/api/{path}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .await;
    (response.status().as_u16(), response.text())
}

pub fn package(
    id: &str,
    version: &str,
    fixture: Fixture,
    sections: &str,
    files: &[(&str, &[u8])],
) -> Vec<u8> {
    let component = fixtures::build(fixture).expect("build the guest component");
    let manifest = format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\nruntime = \"component\"\nentry = \"component.wasm\"\n{sections}{}",
        fixture.provides()
    );
    let mut all = vec![("component.wasm", component.as_slice())];
    all.extend_from_slice(files);
    build_acpkg(&manifest, &all).expect("build package")
}

fn seed(id: &str) -> u8 {
    id.bytes().fold(7, u8::wrapping_add)
}

fn list(entry: &mut RegistryPackageEntry, package: &[u8], signer: &SigningKey) {
    let key = hex::encode(signer.verifying_key().to_bytes());
    let Ok(admitted) =
        verify_component_package(package, &entry.sha256, &key, &entry.signature_ed25519)
    else {
        return;
    };
    let listing = admitted.manifest().listing.clone();
    entry.artwork = artwork::declared(&listing)
        .into_iter()
        .filter_map(|(role, path)| artwork::describe(role, path, admitted.files().get(path)?).ok())
        .collect();
    entry.listing = listing;
}
