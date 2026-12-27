use std::sync::Arc;

use acloud_apps::{
    ArtifactRef, ComponentArtifact, ComponentEdge, ComponentError, ComponentImport,
    ComponentInstall, ComponentPage, ComponentPlan, ComponentStaging, ComponentSubscription,
    Cutover, DEFAULT_COMPONENT_SCOPE, Generation, PluginArtwork, RequestedCapability, Returned,
    Schema, prepare,
};
use acloud_base::Tx;
use acloud_core::iam::By;
use acloud_mail::fail_overdue;
use acloud_store::Migration;
use bytes::Bytes;
use futures_util::stream;
use serde_json::Value;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::Serving;
use super::platform::SchemaFailure;
use crate::support::by::Operator;
use crate::support::precompressed::precompressed;

pub(crate) struct AppInstall {
    pub(crate) plugin: String,
    pub(crate) version: String,
    pub(crate) digest: String,
    pub(crate) authority: String,
    pub(crate) manifest: Value,
    pub(crate) imports: Vec<ComponentImport>,
    pub(crate) exports: Vec<String>,
    pub(crate) registry_id: Option<String>,
    pub(crate) operator: Operator,
    pub(crate) capabilities: Vec<(String, Option<String>)>,
    pub(crate) connections: Vec<ComponentEdge>,
    pub(crate) artwork: Option<Vec<(PluginArtwork, Bytes)>>,
    pub(crate) page: Option<ComponentPage>,
    pub(crate) page_files: Vec<Bytes>,
    pub(crate) subscriptions: Option<Vec<ComponentSubscription>>,
    pub(crate) expected_revision: i64,
    pub(crate) turn_on: bool,
    pub(crate) migrations: Vec<Migration>,
    pub(crate) code: Code,
}

pub(crate) enum Code {
    Stored(String),
    New(Bytes),
}

impl Code {
    fn hash(&self) -> String {
        match self {
            Self::Stored(hash) => hash.clone(),
            Self::New(bytes) => blake3::hash(bytes).to_hex().to_string(),
        }
    }
}

impl AppInstall {
    fn unstored(&self) -> Option<&Bytes> {
        match &self.code {
            Code::New(bytes) => Some(bytes),
            Code::Stored(_) => None,
        }
    }
}

fn described(app: &AppInstall) -> Option<Vec<PluginArtwork>> {
    let files = app.artwork.as_ref()?;
    Some(files.iter().map(|(file, _)| file.clone()).collect())
}

fn requested(app: &AppInstall) -> Vec<RequestedCapability<'_>> {
    app.capabilities
        .iter()
        .map(|(capability, resource)| RequestedCapability {
            capability,
            resource: resource.as_deref(),
        })
        .collect()
}

impl Engine {
    pub(super) async fn install_app(&self, app: AppInstall) -> Result<Generation, RuntimeFailure> {
        let app = compressed(app).await?;
        let blob_hash = app.code.hash();
        let capabilities = requested(&app);
        let artwork = described(&app);
        let by = app.operator.by(&self.cloud);
        let known = acloud_apps::installed(&mut *self.cloud.connection().await?).await?;
        let is_first = !known.iter().any(|known| known.id == app.plugin);
        let install = ComponentInstall {
            scope: DEFAULT_COMPONENT_SCOPE,
            staging: staging(&app, &blob_hash),
            capabilities: &capabilities,
            connections: &app.connections,
            artwork: artwork.as_deref(),
            page: app.page.as_ref(),
            subscriptions: app.subscriptions.as_deref(),
            expected_revision: app.expected_revision,
            cutover: Cutover::Drain,
            turn_on: app.turn_on || is_first,
        };
        let planned = acloud_apps::plan(&self.cloud.base, &install, &by).await?;
        let number = self.next_number().await?;
        let new = ArtifactRef::new(app.plugin.clone(), app.digest.clone());
        let unstored = app.unstored().map(|bytes| (&new, bytes));
        let prepared = self.prepare(number, &planned.graph, unstored).await?;
        let _switching = self.switching.lock().await;
        let outcome = self
            .carried_out(&app, (&install, &planned), &prepared, is_first)
            .await;
        match outcome {
            Ok(generation) if generation.generation == number => {
                self.install(prepared);
                Ok(generation)
            }
            other => {
                self.retire(Arc::new(prepared));
                other
            }
        }
    }

    async fn carried_out(
        &self,
        app: &AppInstall,
        (install, planned): (&ComponentInstall<'_>, &ComponentPlan),
        prepared: &Serving,
        is_first: bool,
    ) -> Result<Generation, RuntimeFailure> {
        let by = app.operator.by(&self.cloud);
        let again = acloud_apps::plan(&self.cloud.base, install, &by).await?;
        let is_same = again.graph == planned.graph;
        self.require_unchanged(prepared.number, is_same, install.expected_revision)
            .await?;
        self.ready(app, is_first.then_some(&install.staging))
            .await?;
        self.try_new_parts(prepared).await?;
        self.stored(install, planned, &by).await
    }

    async fn stored(
        &self,
        install: &ComponentInstall<'_>,
        planned: &ComponentPlan,
        by: &By<'_>,
    ) -> Result<Generation, RuntimeFailure> {
        let mut tx = self.cloud.base.begin();
        let (generation, returned) = acloud_apps::install(&mut tx, install, planned, by).await?;
        settle(&mut tx, &returned).await?;
        tx.commit().await?;
        Ok(generation)
    }

    async fn ready(
        &self,
        app: &AppInstall,
        first: Option<&ComponentStaging<'_>>,
    ) -> Result<(), RuntimeFailure> {
        let schema = match (&app.code, first) {
            (Code::New(_), None) => Schema::Package {
                manifest: &app.manifest,
                migrations: &app.migrations,
            },
            _ => Schema::Staged {
                digest: &app.digest,
            },
        };
        let staging = first.filter(|_| matches!(app.code, Code::New(_)));
        if let Some(staging) = staging {
            self.keep(app).await?;
            self.stage(staging, &app.operator).await?;
        }
        let by = app.operator.by(&self.cloud);
        let wanted = (app.plugin.as_str(), schema);
        prepare(&self.services.sql, &self.cloud.base, wanted, &by)
            .await
            .map_err(|error| SchemaFailure {
                plugin: app.plugin.clone(),
                error,
            })?;
        if staging.is_some() {
            return Ok(());
        }
        self.keep(app).await
    }

    async fn stage(
        &self,
        staging: &ComponentStaging<'_>,
        operator: &Operator,
    ) -> Result<(), RuntimeFailure> {
        let by = operator.by(&self.cloud);
        let mut tx = self.cloud.base.begin();
        match acloud_apps::stage(&mut tx, staging, &by).await {
            Ok(returned) => {
                settle(&mut tx, &returned).await?;
                Ok(tx.commit().await?)
            }
            Err(ComponentError::Core(error)) if error.is_unique_violation() => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    async fn keep(&self, app: &AppInstall) -> Result<(), RuntimeFailure> {
        let code = app.unstored();
        let artwork = app.artwork.iter().flatten().map(|(_, bytes)| bytes);
        for bytes in code.into_iter().chain(artwork).chain(&app.page_files) {
            let chunk = Ok::<Bytes, std::io::Error>(bytes.clone());
            self.cloud
                .blobs
                .store(stream::iter([chunk]), None, ())
                .await?;
        }
        Ok(())
    }
}

async fn settle(tx: &mut Tx, returned: &Returned) -> Result<(), RuntimeFailure> {
    if let Some(app) = returned.app() {
        fail_overdue(tx.conn().await?, app).await?;
    }
    Ok(())
}

async fn compressed(mut app: AppInstall) -> Result<AppInstall, RuntimeFailure> {
    let Some(page) = app.page.take() else {
        return Ok(app);
    };
    let files = std::mem::take(&mut app.page_files);
    let (page, page_files) = tokio::task::spawn_blocking(move || precompressed(page, files))
        .await
        .map_err(|_| RuntimeFailure::Stopped)?;
    Ok(AppInstall {
        page: Some(page),
        page_files,
        ..app
    })
}

fn staging<'a>(app: &'a AppInstall, blob_hash: &'a str) -> ComponentStaging<'a> {
    ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: &app.plugin,
            version: &app.version,
            digest: &app.digest,
            blob_hash,
            authority: &app.authority,
        },
        manifest: &app.manifest,
        imports: &app.imports,
        exports: &app.exports,
        migrations: &app.migrations,
        registry_id: app.registry_id.as_deref(),
    }
}
