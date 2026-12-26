use std::sync::Arc;

use acloud_core::plugins::{
    self, ArtifactRef, ComponentArtifact, ComponentEdge, ComponentError, ComponentImport,
    ComponentInstall, ComponentPage, ComponentStaging, ComponentSubscription, Cutover,
    DEFAULT_COMPONENT_SCOPE, Generation, PluginArtwork, RequestedCapability,
};
use acloud_store::Migration;
use bytes::Bytes;
use futures_util::stream;
use serde_json::Value;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::Serving;
use super::platform::SchemaFailure;
use crate::services::store::precompressed;
use crate::support::by::Operator;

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
        let _switching = self.switching.lock().await;
        let blob_hash = app.code.hash();
        let capabilities = requested(&app);
        let artwork = described(&app);
        let installer = &self.cloud.plugins.installer;
        let by = app.operator.by(&self.cloud);
        let known = plugins::installed(&mut *self.cloud.connection().await?).await?;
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
        let planned = installer.plan(&install, &by).await?;
        let number = plugins::standing(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
        )
        .await?
        .active
        .unwrap_or(0)
            + 1;
        let new = ArtifactRef::new(app.plugin.clone(), app.digest.clone());
        let unstored = app.unstored().map(|bytes| (&new, bytes));
        let prepared = self.prepare(number, &planned.graph, unstored).await?;
        let first = is_first.then_some(&install.staging);
        let ready = self.ready(&app, first).await;
        let outcome = match self.with_parts(ready, &prepared).await {
            Ok(()) => installer
                .install(&install, &planned, &by)
                .await
                .map_err(RuntimeFailure::from),
            Err(error) => Err(error),
        };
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

    async fn with_parts(
        &self,
        ready: Result<(), RuntimeFailure>,
        prepared: &Serving,
    ) -> Result<(), RuntimeFailure> {
        ready?;
        self.try_new_parts(prepared).await
    }

    async fn ready(
        &self,
        app: &AppInstall,
        first: Option<&ComponentStaging<'_>>,
    ) -> Result<(), RuntimeFailure> {
        let sql = &self.services.sql;
        let schema = |error| SchemaFailure {
            plugin: app.plugin.clone(),
            error,
        };
        match (&app.code, first) {
            (Code::New(_), Some(staging)) => {
                self.keep(app).await?;
                self.stage(staging, &app.operator).await?;
                self.cloud
                    .plugins
                    .installer
                    .prepare_release_store(sql, &app.plugin, &app.digest)
                    .await
                    .map_err(schema)?;
                return Ok(());
            }
            (Code::New(_), None) => {
                self.cloud
                    .plugins
                    .installer
                    .prepare_package_store(sql, &app.plugin, &app.manifest, &app.migrations)
                    .await
            }
            (Code::Stored(_), _) => {
                self.cloud
                    .plugins
                    .installer
                    .prepare_release_store(sql, &app.plugin, &app.digest)
                    .await
            }
        }
        .map_err(schema)?;
        self.keep(app).await
    }

    async fn stage(
        &self,
        staging: &ComponentStaging<'_>,
        operator: &Operator,
    ) -> Result<(), RuntimeFailure> {
        let by = operator.by(&self.cloud);
        match self.cloud.plugins.installer.stage(staging, &by).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(ComponentError::AdmissionRefused.into()),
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
