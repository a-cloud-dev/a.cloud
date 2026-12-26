use acloud_core::iam::By;
use acloud_core::testing::plugin_sql as stmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use acloud_core::capabilities::{FREE_INTERFACES, Host};
use acloud_core::plugins::{
    self, ArtifactRef, ComponentError, ComponentGrant, ComponentSubscription, Cutover,
    DEFAULT_COMPONENT_SCOPE, Expected, Generation, To, switch,
};
use acloud_core::testing::outside::without_painter;
use acloud_core::testing::{TestDatabase, create_database};
use acloud_core::users::NewUser;
use acloud_core::{Cloud, CloudConfig};
use acloud_platform::{Border, Outbound, Outward, Platform};
use acloud_runtime::{
    Artifact, AuditSink, Authorizer, Budget, Call, Caller, Denial, Digest, EntryRecord,
    EntryRequest, Error, GenerationId, GenerationSpec, HopRecord, HopRequest, Identity, Limits,
    PluginId, Provider, Runtime, Scope, TenantId, Val, Zone,
};
use acloud_store::{Limits as StoreLimits, Migration, Plan, Stores};
use bytes::Bytes;
use tokio_util::sync::CancellationToken;

use crate::guest::guest;
use crate::manifest::{SUBSCRIBED, manifest};
use crate::roles::DropRoles;
use crate::staging::stage;
pub use crate::vault::TestVault;

pub const SCOPE: &str = DEFAULT_COMPONENT_SCOPE;
pub const NOTES: &str = "notes";
pub const OTHER: &str = "other";
pub const HOSTS: [&str; 4] = [
    "api.example.test",
    "other.example.test",
    "private.example.test",
    "ungranted.example.test",
];
pub const PROBE: &str = "zz:probe/probe@1.0.0";
pub const INTERFACES: [&str; 17] = [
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
    "mail-submission",
    "secrets",
    "servers",
    "http-client",
    "files",
];

pub fn database_url() -> String {
    std::env::var("DATABASE_URL").unwrap()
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
    pub sql: Stores,
    pub capabilities: Host,
    pub runtime: Arc<Runtime>,
    pub audit: Arc<Audit>,
    pub generation: i64,
    pub ada: i64,
    pub bob: i64,
    pub database: String,
    _database: DropRoles,
    _dir: tempfile::TempDir,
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
        app_key: "a key only of the tests".to_owned(),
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

pub async fn install(cloud: &Cloud, plugin: &str) -> ArtifactRef {
    let artifact = stage(cloud, plugin, "1.0.0", &manifest()).await.unwrap();
    turn(cloud, plugin, true).await.unwrap();
    artifact
}

pub fn subscription(artifact: &ArtifactRef, source: &str, name: &str) -> ComponentSubscription {
    ComponentSubscription {
        consumer: artifact.plugin.clone(),
        consumer_digest: artifact.digest.clone(),
        source: source.to_owned(),
        name: name.to_owned(),
        approved: true,
        text: None,
        sender: None,
        undeclared: false,
    }
}

async fn grant_signing(cloud: &Cloud, artifact: &ArtifactRef, name: &str) {
    let signing = ComponentGrant {
        scope: SCOPE,
        plugin: &artifact.plugin,
        capability: if name == "ticket_key" {
            "signing"
        } else {
            "own-signing"
        },
        resource: Some(name),
    };
    cloud
        .plugins
        .permissions
        .grant(&signing, &artifact.digest, &By::System("test"))
        .await
        .unwrap();
}

pub async fn turn(cloud: &Cloud, plugin: &str, is_on: bool) -> Result<(), ComponentError> {
    let mut tx = cloud.base.begin();
    plugins::turn(&mut tx, plugin, is_on, &By::System("test")).await?;
    Ok(tx.commit().await?)
}

pub async fn uninstall(cloud: &Cloud, plugin: &str) -> Result<(), ComponentError> {
    let mut tx = cloud.base.begin();
    plugins::uninstall(&mut tx, plugin, &By::System("test")).await?;
    Ok(tx.commit().await?)
}

pub async fn switched(cloud: &Cloud, scope: &str, artifacts: &[ArtifactRef]) -> Generation {
    let mut tx = cloud.base.begin();
    let to = To::Releases(artifacts);
    let by = By::System("test");
    let generation = switch(&mut tx, scope, to, Expected::Current, Cutover::Drain, &by)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    generation
}

pub async fn activate(cloud: &Cloud, artifacts: &[ArtifactRef]) -> i64 {
    let plugins = &cloud.plugins;
    for artifact in artifacts {
        for (source, name) in SUBSCRIBED {
            let approved = subscription(artifact, source, name);
            plugins
                .permissions
                .subscribe(SCOPE, &approved, &By::System("test"))
                .await
                .unwrap();
        }
    }
    let generation = switched(cloud, SCOPE, artifacts).await;
    for artifact in artifacts {
        for name in INTERFACES {
            let capability = format!("acloud:platform/{name}");
            if FREE_INTERFACES.contains(&capability.as_str()) {
                continue;
            }
            let grant = ComponentGrant {
                scope: SCOPE,
                plugin: &artifact.plugin,
                capability: &capability,
                resource: None,
            };
            plugins
                .permissions
                .grant(&grant, &artifact.digest, &By::System("test"))
                .await
                .unwrap();
        }
        for name in ["ticket_key", "mail-a", "mail-b"] {
            grant_signing(cloud, artifact, name).await;
        }
        for host in HOSTS.iter().filter(|host| !host.starts_with("ungranted")) {
            let grant = ComponentGrant {
                scope: SCOPE,
                plugin: &artifact.plugin,
                capability: "http",
                resource: Some(host),
            };
            plugins
                .permissions
                .grant(&grant, &artifact.digest, &By::System("test"))
                .await
                .unwrap();
        }
    }
    generation.generation
}

impl Env {
    pub async fn as_user(&self, user: i64, step: &[&str]) -> String {
        let call = self.invocation(NOTES, user, "main", &[step]);
        self.call(call, Duration::from_secs(30))
            .await
            .unwrap()
            .remove(0)
    }

    pub async fn done(&self, user: i64, step: &[&str]) -> String {
        let line = self.as_user(user, step).await;
        line.strip_prefix("ok:")
            .unwrap_or_else(|| panic!("{step:?} answered {line}"))
            .to_owned()
    }

    pub async fn new() -> Self {
        Self::with(StoreLimits::default(), Limits::default()).await
    }

    pub async fn with(sql_limits: StoreLimits, limits: Limits) -> Self {
        Self::build(sql_limits, limits, Outbound::default(), None).await
    }

    pub async fn with_outbound(outbound: Outbound) -> Self {
        Self::build(StoreLimits::default(), Limits::default(), outbound, None).await
    }

    pub async fn behind(outbound: Outbound, outward: Outward) -> Self {
        let (sql, limits) = (StoreLimits::default(), Limits::default());
        Self::build(sql, limits, outbound, Some(outward)).await
    }

    async fn build(
        sql_limits: StoreLimits,
        limits: Limits,
        outbound: Outbound,
        outward: Option<Outward>,
    ) -> Self {
        let (cloud, database, dir) = open_cloud().await;
        let border = outward.map(|outward| Border::new(Arc::new(outward), cloud.access.clone()));
        let outbound = Outbound { border, ..outbound };
        let url = database.url.clone();
        let ada = user(&cloud, "ada", "Ada Lovelace", true).await;
        let bob = user(&cloud, "bob", "Bob", false).await;
        let artifacts = [install(&cloud, NOTES).await, install(&cloud, OTHER).await];
        let generation = activate(&cloud, &artifacts).await;
        let (db, owner) = (cloud.db.clone(), cloud.owner.clone());
        let sql = Stores::new(db, owner, Arc::new(TestVault), sql_limits);
        let capabilities = Host::new(&cloud, without_painter(Arc::new(TestVault)));
        let platform =
            Platform::with_outbound(capabilities.clone(), sql.clone(), outbound).unwrap();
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
                unbound: Vec::new(),
                optional: Vec::new(),
                kept: Vec::new(),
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
        let schema = [migration(1, stmt::NOTES_SCHEMA)];
        let plan = Plan::new(&schema, None).unwrap();
        self.sql.migrate(plugin, &plan).await.unwrap();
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
                read_only: false,
            },
            files: Vec::new(),
        }
    }

    pub async fn call(&self, call: Call, timeout: Duration) -> Result<Vec<String>, Error> {
        let budget = Budget {
            timeout,
            fuel: 2_000_000_000,
            value_bytes: None,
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
}
