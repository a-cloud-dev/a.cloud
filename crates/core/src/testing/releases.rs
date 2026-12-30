use crate::iam::By;
use crate::testing::committed;
use acloud_apps::{Trust, Which};
use acloud_rights::{Actor, Hop, Verdict, Who};
use std::error::Error;

use crate::{Cloud, CloudConfig};
use acloud_apps::{
    ArtifactRef, ComponentArtifact, ComponentEdge, ComponentError, ComponentImport,
    ComponentStaging, Cutover, DEFAULT_COMPONENT_SCOPE, Expected, Generation, PackageFile, To,
    switch, turn, uninstall,
};
use acloud_files::blobs::BlobStream;
use bytes::Bytes;
use serde_json::{Value, json};
use sqlx::PgPool;

pub type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub const SCOPE: &str = DEFAULT_COMPONENT_SCOPE;

pub struct World {
    pub cloud: Cloud,
    pub db: PgPool,
    _dir: tempfile::TempDir,
}

pub fn world(db: PgPool) -> TestResult<World> {
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(db.clone(), dir.path())?;
    Ok(World {
        cloud,
        db,
        _dir: dir,
    })
}

#[derive(Clone)]
pub struct Spec {
    pub plugin: &'static str,
    pub version: &'static str,
    pub imports: Vec<(&'static str, bool)>,
    pub exports: Vec<&'static str>,
    pub manifest: Value,
    pub files: Vec<(&'static str, &'static str)>,
}

pub fn spec(plugin: &'static str) -> Spec {
    Spec {
        plugin,
        version: "1.0.0",
        imports: Vec::new(),
        exports: Vec::new(),
        manifest: json!({}),
        files: Vec::new(),
    }
}

impl Spec {
    pub fn version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }

    pub fn needs(mut self, interface: &'static str) -> Self {
        self.imports.push((interface, true));
        self
    }

    pub fn wants(mut self, interface: &'static str) -> Self {
        self.imports.push((interface, false));
        self
    }

    pub fn offers(mut self, interface: &'static str) -> Self {
        self.exports.push(interface);
        self
    }

    pub fn brings(mut self, path: &'static str, content: &'static str) -> Self {
        self.files.push((path, content));
        self
    }

    pub fn manifest(mut self, manifest: Value) -> Self {
        self.manifest = manifest;
        self
    }
}

pub async fn empty_world(base: &PgPool) -> TestResult<World> {
    let name = format!(
        "acloud_t_{}_{}",
        acloud_base::secret::unix_now(),
        acloud_base::secret::random_token(10).to_lowercase()
    );
    sqlx::query(&format!("CREATE DATABASE \"{name}\""))
        .execute(base)
        .await?;
    let url = std::env::var("DATABASE_URL")?;
    let (server, _) = url.rsplit_once('/').ok_or("DATABASE_URL has no database")?;
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::open(&CloudConfig {
        database_url: format!("{server}/{name}"),
        data: dir.path().to_path_buf(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    })
    .await?;
    Ok(World {
        db: cloud.db.clone(),
        cloud,
        _dir: dir,
    })
}

pub fn authority_of(plugin: &str) -> String {
    format!("authority-{plugin}")
}

impl World {
    pub async fn admit(&self, staging: &ComponentStaging<'_>) -> Result<(), ComponentError> {
        let by = By::System("test");
        committed(&self.cloud, async |tx| {
            acloud_apps::stage(tx, staging, &by).await.map(drop)
        })
        .await
    }

    pub async fn trust(&self, authority: &str, is_trusted: bool) -> Result<(), ComponentError> {
        let (whom, by) = (Trust::Authority(authority), By::System("test"));
        committed(&self.cloud, async |tx| {
            acloud_apps::trust(tx, whom, is_trusted, &by).await
        })
        .await
    }

    pub async fn stage(&self, spec: Spec) -> TestResult<ArtifactRef> {
        let content = format!("{}@{}", spec.plugin, spec.version);
        let digest = blake3::hash(content.as_bytes()).to_hex().to_string();
        let stored = self.store(content.into_bytes()).await?;
        let mut files = Vec::new();
        for (path, content) in &spec.files {
            files.push(PackageFile {
                path: (*path).to_owned(),
                size: i64::try_from(content.len())?,
                blob_hash: self.store(content.as_bytes().to_vec()).await?,
            });
        }
        let authority = authority_of(spec.plugin);
        self.trust(&authority, true).await?;
        let imports: Vec<_> = spec
            .imports
            .iter()
            .map(|(interface, required)| ComponentImport::new(*interface, *required))
            .collect();
        let exports: Vec<_> = spec.exports.iter().map(|id| (*id).to_owned()).collect();
        committed(&self.cloud, async |tx| {
            acloud_apps::stage(
                tx,
                &ComponentStaging {
                    artifact: ComponentArtifact {
                        plugin_id: spec.plugin,
                        version: spec.version,
                        digest: &digest,
                        blob_hash: &stored,
                        authority: &authority,
                    },
                    manifest: &spec.manifest,
                    imports: &imports,
                    exports: &exports,
                    migrations: &[],
                    files: &files,
                    registry_id: None,
                },
                &By::System("test"),
            )
            .await
            .map(drop)
        })
        .await?;
        self.turn(spec.plugin, true).await?;
        Ok(ArtifactRef::new(spec.plugin, digest))
    }

    pub async fn turn(&self, plugin: &str, is_on: bool) -> Result<(), ComponentError> {
        let mut tx = self.cloud.base.begin();
        turn(&mut tx, plugin, is_on, &By::System("test")).await?;
        Ok(tx.commit().await?)
    }

    pub async fn uninstall(&self, plugin: &str) -> Result<(), ComponentError> {
        let mut tx = self.cloud.base.begin();
        uninstall(&mut tx, plugin, &By::System("test")).await?;
        Ok(tx.commit().await?)
    }

    pub async fn switch(
        &self,
        scope: &str,
        to: To<'_>,
        expected: Expected,
        cutover: Cutover,
    ) -> Result<Generation, ComponentError> {
        let mut tx = self.cloud.base.begin();
        let by = By::System("test");
        let generation = switch(&mut tx, scope, to, expected, cutover, &by).await?;
        tx.commit().await?;
        Ok(generation)
    }

    pub async fn store(&self, content: Vec<u8>) -> TestResult<String> {
        let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
            Bytes::from(content),
        )]));
        Ok(self.cloud.blobs.store(stream, None, ()).await?.0.hash)
    }

    pub async fn approve(
        &self,
        consumer: &ArtifactRef,
        interface: &str,
        provider: &ArtifactRef,
    ) -> TestResult<ComponentEdge> {
        self.approve_in(SCOPE, consumer, interface, provider).await
    }

    pub async fn approve_in(
        &self,
        scope: &str,
        consumer: &ArtifactRef,
        interface: &str,
        provider: &ArtifactRef,
    ) -> TestResult<ComponentEdge> {
        let edge = edge(consumer, interface, provider);
        committed(&self.cloud, async |tx| {
            acloud_apps::permit(
                tx,
                scope,
                acloud_apps::Change::Connect(&edge),
                &By::System("test"),
            )
            .await
        })
        .await?;
        Ok(edge)
    }

    pub async fn revoke(&self, edge: &ComponentEdge) -> TestResult {
        committed(&self.cloud, async |tx| {
            acloud_apps::permit(
                tx,
                SCOPE,
                acloud_apps::Change::Disconnect(edge),
                &By::System("test"),
            )
            .await
        })
        .await?;
        Ok(())
    }

    pub async fn activate(&self, artifacts: &[&ArtifactRef]) -> Result<Generation, ComponentError> {
        self.activate_in(SCOPE, artifacts, Cutover::Drain).await
    }

    pub async fn activate_in(
        &self,
        scope: &str,
        artifacts: &[&ArtifactRef],
        cutover: Cutover,
    ) -> Result<Generation, ComponentError> {
        let artifacts: Vec<ArtifactRef> = artifacts.iter().map(|a| (*a).clone()).collect();
        let expected_revision = acloud_apps::standing(&mut *self.cloud.connection().await?, scope)
            .await?
            .revision;
        let to = To::Releases(&artifacts);
        let expected = Expected::Revision(expected_revision);
        self.switch(scope, to, expected, cutover).await
    }

    pub async fn provider_of(
        &self,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> TestResult<Option<String>> {
        Ok(self
            .hop(SCOPE, generation, consumer, interface)
            .await?
            .map(|hop| hop.provider_digest))
    }

    pub async fn hop(
        &self,
        scope: &str,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> TestResult<Option<Hop>> {
        Ok(
            match self.verdict(scope, generation, consumer, interface).await? {
                Verdict::Allowed(hop) => Some(hop),
                Verdict::Refused(_) | Verdict::Unavailable(_) => None,
            },
        )
    }

    pub async fn verdict(
        &self,
        scope: &str,
        generation: i64,
        consumer: &str,
        interface: &str,
    ) -> TestResult<Verdict<Hop>> {
        let actor = Actor {
            scope,
            generation,
            who: Who::Service(consumer),
            zone: "",
        };
        let rights = self.cloud.rights();
        Ok(rights.hop(&actor, consumer, interface).await?)
    }

    pub async fn live_blob(&self, generation: i64, plugin: &str) -> TestResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT blob_hash FROM plugin_component_live_members
             WHERE scope = $1 AND generation = $2 AND plugin_id = $3",
        )
        .bind(SCOPE)
        .bind(generation)
        .bind(plugin)
        .fetch_optional(&self.db)
        .await?)
    }

    pub async fn active_generation(&self, scope: &str) -> TestResult<Option<i64>> {
        Ok(
            acloud_apps::generation(&mut *self.cloud.connection().await?, scope, Which::Active)
                .await?
                .map(|active| active.generation),
        )
    }

    pub async fn audited(&self, action: &str) -> TestResult<i64> {
        Ok(
            sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE action = $1")
                .bind(action)
                .fetch_one(&self.db)
                .await?,
        )
    }
}

pub fn edge(consumer: &ArtifactRef, interface: &str, provider: &ArtifactRef) -> ComponentEdge {
    ComponentEdge {
        consumer: consumer.plugin.clone(),
        consumer_digest: consumer.digest.clone(),
        interface: interface.to_owned(),
        provider: provider.plugin.clone(),
        provider_digest: provider.digest.clone(),
    }
}

pub const QUERY: &str = "vendor:data/query@1.0.0";
pub const STORE: &str = "vendor:data/store@1.0.0";

pub struct Chain {
    pub app: ArtifactRef,
    pub middle: ArtifactRef,
    pub base: ArtifactRef,
    pub query: ComponentEdge,
    pub store: ComponentEdge,
}

impl Chain {
    pub fn all(&self) -> [&ArtifactRef; 3] {
        [&self.app, &self.middle, &self.base]
    }
}

pub async fn chain(world: &World) -> TestResult<Chain> {
    let app = world.stage(spec("app").needs(QUERY)).await?;
    let middle = world
        .stage(spec("middle").offers(QUERY).needs(STORE))
        .await?;
    let base = world.stage(spec("base").offers(STORE)).await?;
    let query = world.approve(&app, QUERY, &middle).await?;
    let store = world.approve(&middle, STORE, &base).await?;
    Ok(Chain {
        app,
        middle,
        base,
        query,
        store,
    })
}
