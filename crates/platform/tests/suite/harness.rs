use acloud_core::testing::plugin_sql as stmt;
use acloud_core::testing::plugin_store as store;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use acloud_core::capabilities::Capabilities;
use acloud_core::capabilities::sql::{Migration, SecretVault, SqlHost, SqlLimits, VaultError};
use acloud_core::plugins::{
    Activation, ArtifactRef, ComponentArtifact, ComponentGrant, ComponentStaging,
    ComponentSubscription, Cutover, DEFAULT_COMPONENT_SCOPE,
};
use acloud_core::testing::{TestDatabase, create_database};
use acloud_core::users::NewUser;
use acloud_core::{BlobStream, Cloud, CloudConfig};
use acloud_platform::Platform;
use acloud_runtime::{
    Artifact, AuditSink, Authorizer, Budget, Call, Caller, Denial, Digest, EntryRecord,
    EntryRequest, Error, GenerationId, GenerationSpec, HopRecord, HopRequest, Identity, Limits,
    PluginId, Provider, Runtime, Scope, TenantId, Val, Zone,
};
use bytes::Bytes;
use serde_json::json;
use sqlx::{Connection, PgConnection};
use tokio_util::sync::CancellationToken;

use crate::guest::guest;

pub const SCOPE: &str = DEFAULT_COMPONENT_SCOPE;
pub const NOTES: &str = "notes";
pub const OTHER: &str = "other";
pub const PROBE: &str = "zz:probe/probe@1.0.0";
pub const INTERFACES: [&str; 12] = [
    "identity",
    "authorization",
    "sql",
    "config",
    "log",
    "events",
    "jobs",
    "notifications",
    "directory",
    "search",
    "live",
    "blobs",
];

pub fn database_url() -> String {
    std::env::var("DATABASE_URL").unwrap()
}

pub struct TestVault;

impl SecretVault for TestVault {
    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        Ok(format!("test:{}", plain.chars().rev().collect::<String>()))
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        let reversed = sealed.strip_prefix("test:").ok_or(VaultError)?;
        Ok(reversed.chars().rev().collect())
    }
}

struct EntryOnly;

#[async_trait::async_trait]
impl Authorizer for EntryOnly {
    async fn authorize_entry(&self, _: &EntryRequest) -> Result<(), Denial> {
        Ok(())
    }

    async fn authorize(&self, _: &HopRequest) -> Result<Provider, Denial> {
        Err(Denial::new("no grant"))
    }
}

#[derive(Default)]
pub struct Audit {
    pub hops: Mutex<Vec<HopRecord>>,
}

impl AuditSink for Audit {
    fn record(&self, hop: HopRecord) {
        self.hops.lock().unwrap().push(hop);
    }

    fn record_entry(&self, _: EntryRecord) {}
}

pub struct Env {
    pub cloud: Cloud,
    pub sql: SqlHost,
    pub capabilities: Capabilities,
    pub runtime: Arc<Runtime>,
    pub audit: Arc<Audit>,
    pub generation: i64,
    pub ada: i64,
    pub bob: i64,
    pub database: String,
    _database: DropRoles,
    _dir: tempfile::TempDir,
}

struct DropRoles {
    database: Option<TestDatabase>,
    url: String,
}

impl Drop for DropRoles {
    fn drop(&mut self) {
        let (url, database) = (self.url.clone(), self.database.take());
        let work = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let roles = runtime.block_on(async {
                let mut connection = PgConnection::connect(&url).await.unwrap();
                store::plugin_roles(&mut connection)
                    .await
                    .unwrap_or_default()
            });
            drop(database);
            runtime.block_on(async {
                let mut admin = PgConnection::connect(&database_url()).await.unwrap();
                store::drop_roles(&mut admin, &roles).await;
            });
        });
        let _ = work.join();
    }
}

pub fn migration(number: i64, statements: &str) -> Migration {
    Migration {
        number,
        name: format!("m{number}"),
        statements: statements.to_owned(),
    }
}

pub async fn open_cloud() -> (Cloud, TestDatabase, tempfile::TempDir) {
    let database = create_database(&database_url()).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cloud = Cloud::open(&CloudConfig {
        database_url: database.url.clone(),
        data: dir.path().to_path_buf(),
        max_connections: 5,
    })
    .await
    .unwrap();
    (cloud, database, dir)
}

pub async fn user(cloud: &Cloud, username: &str, display: &str, is_admin: bool) -> i64 {
    cloud
        .users
        .create(NewUser {
            username: username.into(),
            display_name: display.into(),
            email: None,
            password: format!("{username}-test-password-7"),
            is_admin,
            quota_bytes: None,
        })
        .await
        .unwrap()
        .id
}

fn manifest() -> serde_json::Value {
    let scopes: Vec<String> = INTERFACES
        .iter()
        .map(|name| format!("acloud:platform/{name}"))
        .collect();
    json!({
        "capabilities": {"scopes": scopes},
        "subscriptions": [{"source": "notes", "name": "page.saved"},
            {"source": "platform", "name": "person.removed"}],
        "events": [
            {"name": "page.saved", "subject": "page", "text": "A page was saved."},
            {"name": "page.ignored", "subject": "page", "text": "A page was ignored."}],
        "notifications": {"shared": {"en": "{title} is shared with you",
            "de": "{title} ist für dich freigegeben"}},
        "jobs": [{"name": "digest"}, {"name": "hourly", "every": "1h"}],
        "resources": [{"kind": "page", "actions": ["share", "read", "write", "delete"],
            "roles": {"reader": ["read"]}}],
        "config": {"instance": {
            "limit": {"type": "integer", "default": "5"},
            "label": {"type": "text"},
            "token": {"type": "secret"}
        }}
    })
}

async fn install(cloud: &Cloud, plugin: &str) -> ArtifactRef {
    let digest = blake3::hash(guest()).to_hex().to_string();
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from_static(guest()),
    )]));
    let blob = cloud.blobs.store(stream, None).await.unwrap().hash;
    let authority = format!("authority-{plugin}");
    let plugins = &cloud.plugins;
    plugins
        .set_component_authority(&authority, true, None)
        .await
        .unwrap();
    let manifest = manifest();
    plugins
        .stage_component_artifact(&ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: plugin,
                version: "1.0.0",
                digest: &digest,
                blob_hash: &blob,
                authority: &authority,
            },
            manifest: &manifest,
            imports: &[],
            exports: &["acloud:platform/search-source@1.0.0".to_owned()],
            migrations: &[],
            registry_id: None,
            actor: None,
        })
        .await
        .unwrap();
    plugins
        .set_component_desired_enabled(plugin, true, None)
        .await
        .unwrap();
    ArtifactRef::new(plugin, digest)
}

pub fn subscription(artifact: &ArtifactRef, source: &str, name: &str) -> ComponentSubscription {
    ComponentSubscription {
        consumer: artifact.plugin.clone(),
        consumer_digest: artifact.digest.clone(),
        source: source.to_owned(),
        name: name.to_owned(),
        approved: true,
        text: None,
        undeclared: false,
    }
}

async fn activate(cloud: &Cloud, artifacts: &[ArtifactRef]) -> i64 {
    let plugins = &cloud.plugins;
    for artifact in artifacts {
        for (source, name) in [("notes", "page.saved"), ("platform", "person.removed")] {
            let approved = subscription(artifact, source, name);
            plugins
                .set_component_subscription(SCOPE, &approved, None)
                .await
                .unwrap();
        }
    }
    let generation = plugins
        .activate_component_generation(&Activation {
            scope: SCOPE,
            artifacts,
            expected_revision: plugins.component_revision(SCOPE).await.unwrap(),
            cutover: Cutover::Drain,
            actor: None,
        })
        .await
        .unwrap();
    for artifact in artifacts {
        for name in INTERFACES {
            let capability = format!("acloud:platform/{name}");
            let grant = ComponentGrant {
                scope: SCOPE,
                plugin: &artifact.plugin,
                capability: &capability,
                resource: None,
            };
            plugins
                .grant_component_capability(&grant, &artifact.digest, None)
                .await
                .unwrap();
        }
    }
    generation.generation
}

impl Env {
    pub async fn new() -> Self {
        Self::with(SqlLimits::default(), Limits::default()).await
    }

    pub async fn with(sql_limits: SqlLimits, limits: Limits) -> Self {
        let (cloud, database, dir) = open_cloud().await;
        let url = database.url.clone();
        let ada = user(&cloud, "ada", "Ada Lovelace", true).await;
        let bob = user(&cloud, "bob", "Bob", false).await;
        let artifacts = [install(&cloud, NOTES).await, install(&cloud, OTHER).await];
        let generation = activate(&cloud, &artifacts).await;
        let sql = SqlHost::new(cloud.db.clone(), Arc::new(TestVault), sql_limits);
        let capabilities = Capabilities::new(cloud.db.clone()).with_blobs(cloud.blobs.clone());
        let platform = Platform::new(capabilities.clone(), sql.clone()).unwrap();
        let audit = Arc::new(Audit::default());
        let runtime =
            Runtime::start_with_platform(limits, Arc::new(EntryOnly), audit.clone(), platform)
                .await
                .unwrap();
        runtime
            .prepare(GenerationSpec {
                id: GenerationId::numbered(generation, 0),
                artifacts: artifacts
                    .iter()
                    .map(|artifact| Artifact {
                        plugin: PluginId::new(artifact.plugin.as_str()),
                        digest: Digest::new(artifact.digest.as_str()),
                        bytes: Bytes::from_static(guest()),
                    })
                    .collect(),
                edges: Vec::new(),
            })
            .await
            .unwrap();
        Self {
            cloud,
            sql,
            capabilities,
            runtime: Arc::new(runtime),
            audit,
            generation,
            ada,
            bob,
            database: url.clone(),
            _database: DropRoles {
                database: Some(database),
                url,
            },
            _dir: dir,
        }
    }

    pub async fn migrated() -> Self {
        let env = Self::new().await;
        env.migrate(NOTES).await;
        env
    }

    pub async fn migrate(&self, plugin: &str) {
        self.sql
            .migrate(plugin, &[migration(1, stmt::NOTES_SCHEMA)])
            .await
            .unwrap();
    }

    pub fn invocation(&self, plugin: &str, user: i64, tenant: &str, steps: &[&[&str]]) -> Call {
        let steps = steps
            .iter()
            .map(|step| Val::List(step.iter().map(|s| Val::String((*s).into())).collect()))
            .collect();
        Call {
            generation: GenerationId::numbered(self.generation, 0),
            plugin: PluginId::new(plugin),
            interface: PROBE.into(),
            function: "run".into(),
            args: vec![Val::List(steps)],
            caller: Caller {
                scope: Scope::new(SCOPE),
                tenant: TenantId::new(tenant),
                zone: Zone::new("internal"),
                identity: Identity::User(user.to_string().into()),
            },
        }
    }

    pub async fn call(&self, call: Call, timeout: Duration) -> Result<Vec<String>, Error> {
        let budget = Budget {
            timeout,
            fuel: 2_000_000_000,
        };
        let reply = self
            .runtime
            .invoke(call, budget, CancellationToken::new())
            .await?;
        let [Val::List(lines)] = reply.results.as_slice() else {
            panic!("unexpected result");
        };
        Ok(lines
            .iter()
            .map(|line| match line {
                Val::String(text) => text.clone(),
                _ => panic!("unexpected item"),
            })
            .collect())
    }

    pub async fn run(
        &self,
        plugin: &str,
        user: i64,
        tenant: &str,
        steps: &[&[&str]],
    ) -> Vec<String> {
        let call = self.invocation(plugin, user, tenant, steps);
        self.call(call, Duration::from_secs(20)).await.unwrap()
    }

    pub async fn notes(&self, steps: &[&[&str]]) -> Vec<String> {
        self.run(NOTES, self.ada, "main", steps).await
    }

    pub async fn titles(&self, tenant: &str) -> String {
        let steps: &[&[&str]] = &[&["q", stmt::TITLES]];
        self.run(NOTES, self.ada, tenant, steps).await.remove(0)
    }
}
