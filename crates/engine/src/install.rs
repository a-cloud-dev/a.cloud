use std::sync::Arc;

use acloud_apps::{
    ArtifactRef, Code, ComponentArtifact, ComponentError, ComponentInstall, ComponentPlan,
    ComponentStaging, Cutover, DEFAULT_COMPONENT_SCOPE, Generation, Install, PackageFile,
    PluginArtwork, RequestedCapability, Returned, Schema, prepare, require_stored,
};
use acloud_base::Tx;
use acloud_core::iam::By;
use acloud_platform::fail_overdue_mail;
use bytes::Bytes;
use futures_util::stream;

use super::compressed::compressed;
use super::failure::Failure;
use super::generations::Serving;
use super::platform::SchemaFailure;
use super::running::Core;
use acloud_core::iam::Operator;

pub(super) fn hash_of(code: &Code) -> String {
    match code {
        Code::Stored(hash) => hash.clone(),
        Code::New(bytes) => blake3::hash(bytes).to_hex().to_string(),
    }
}

fn unstored(app: &Install) -> Option<&Bytes> {
    match &app.code {
        Code::New(bytes) => Some(bytes),
        Code::Stored(_) => None,
    }
}

pub(super) fn new_code(app: &Install) -> Option<(ArtifactRef, Bytes)> {
    let artifact = ArtifactRef::new(app.plugin.clone(), app.digest.clone());
    unstored(app).map(|bytes| (artifact, bytes.clone()))
}

pub(super) fn described(app: &Install) -> Option<Vec<PluginArtwork>> {
    let files = app.artwork.as_ref()?;
    Some(files.iter().map(|(file, _)| file.clone()).collect())
}

pub(super) fn package_files(app: &Install) -> Vec<PackageFile> {
    let files = app.package_files.iter();
    files.map(|(file, _)| file.clone()).collect()
}

pub(super) fn requested(app: &Install) -> Vec<RequestedCapability<'_>> {
    app.permissions
        .iter()
        .map(|(capability, resource)| RequestedCapability {
            capability,
            resource: resource.as_deref(),
        })
        .collect()
}

impl Core {
    pub(super) async fn install_app(
        &self,
        app: Install,
        operator: &Operator,
        turn_on: bool,
    ) -> Result<Generation, Failure> {
        let app = self.compressed(app).await?;
        let blob_hash = hash_of(&app.code);
        let capabilities = requested(&app);
        let artwork = described(&app);
        let files = package_files(&app);
        let by = operator.by(&self.cloud);
        let known = acloud_apps::installed(&mut *self.cloud.connection().await?).await?;
        let is_first = !known.iter().any(|known| known.id == app.plugin);
        let install = ComponentInstall {
            scope: DEFAULT_COMPONENT_SCOPE,
            staging: staging(&app, &blob_hash, &files),
            capabilities: &capabilities,
            connections: &app.connections,
            artwork: artwork.as_deref(),
            page: app.page.as_ref(),
            subscriptions: app.subscriptions.as_deref(),
            expected_revision: app.revision,
            cutover: Cutover::Drain,
            turn_on: turn_on || is_first,
        };
        let planned = acloud_apps::plan(&self.cloud.base, &install, &by).await?;
        let number = self.next_number().await?;
        let unstored = Vec::from_iter(new_code(&app));
        let prepared = self.prepare(number, &planned.graph, &unstored).await?;
        let _switching = self.switching.lock().await;
        let outcome = self
            .carried_out((&app, operator), (&install, &planned), &prepared, is_first)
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
        (app, operator): (&Install, &Operator),
        (install, planned): (&ComponentInstall<'_>, &ComponentPlan),
        prepared: &Serving,
        is_first: bool,
    ) -> Result<Generation, Failure> {
        let by = operator.by(&self.cloud);
        let again = acloud_apps::plan(&self.cloud.base, install, &by).await?;
        let is_same = again.graph == planned.graph;
        self.require_unchanged(prepared.number, is_same, install.expected_revision)
            .await?;
        self.ready((app, operator), is_first.then_some(&install.staging))
            .await?;
        self.try_new_parts(prepared).await?;
        self.stored(app, (install, planned), &by).await
    }

    async fn stored(
        &self,
        app: &Install,
        (install, planned): (&ComponentInstall<'_>, &ComponentPlan),
        by: &By<'_>,
    ) -> Result<Generation, Failure> {
        let mut tx = self.cloud.base.begin();
        if matches!(app.code, Code::Stored(_)) {
            let wanted = ArtifactRef::new(app.plugin.clone(), app.digest.clone());
            require_stored(&mut tx, install.scope, &wanted, by).await?;
        }
        let (generation, returned) = acloud_apps::install(&mut tx, install, planned, by).await?;
        settle(&mut tx, &returned).await?;
        tx.commit().await?;
        Ok(generation)
    }

    pub(super) async fn ready(
        &self,
        (app, operator): (&Install, &Operator),
        first: Option<&ComponentStaging<'_>>,
    ) -> Result<(), Failure> {
        let schema = match (&app.code, first) {
            (Code::New(_), None) => Schema::Package {
                manifest: &app.manifest,
                migrations: &app.migrations,
            },
            _ => Schema::Staged {
                digest: &app.digest,
            },
        };
        self.keep(app).await?;
        if let Some(staging) = first.filter(|_| matches!(app.code, Code::New(_))) {
            self.stage(staging, operator).await?;
        }
        let by = operator.by(&self.cloud);
        let wanted = (app.plugin.as_str(), schema);
        prepare(&self.services.sql, &self.cloud.base, wanted, &by)
            .await
            .map_err(|error| SchemaFailure {
                plugin: app.plugin.clone(),
                error,
            })?;
        Ok(())
    }

    async fn stage(
        &self,
        staging: &ComponentStaging<'_>,
        operator: &Operator,
    ) -> Result<(), Failure> {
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

    pub(super) async fn compressed(&self, mut app: Install) -> Result<Install, Failure> {
        if app.is_in_development {
            return Ok(app);
        }
        let Some(page) = app.page.take() else {
            return Ok(app);
        };
        let files = std::mem::take(&mut app.page_files);
        let packed = compressed(&self.cloud, page, files).await?;
        tracing::info!(app = %app.plugin, new = packed.new, "the files of an app are compressed");
        Ok(Install {
            page: Some(packed.page),
            page_files: packed.files,
            ..app
        })
    }

    async fn keep(&self, app: &Install) -> Result<(), Failure> {
        let code = unstored(app);
        let artwork = app.artwork.iter().flatten().map(|(_, bytes)| bytes);
        let files = app.package_files.iter().map(|(_, bytes)| bytes);
        let page = app.page_files.iter();
        for bytes in code.into_iter().chain(artwork).chain(page).chain(files) {
            let chunk = Ok::<Bytes, std::io::Error>(bytes.clone());
            self.cloud
                .blobs
                .store(stream::iter([chunk]), None, ())
                .await?;
        }
        Ok(())
    }
}

pub(super) async fn settle(tx: &mut Tx, returned: &Returned) -> Result<(), Failure> {
    if let Some(app) = returned.app() {
        fail_overdue_mail(tx, app).await?;
    }
    Ok(())
}

pub(super) fn staging<'a>(
    app: &'a Install,
    blob_hash: &'a str,
    files: &'a [PackageFile],
) -> ComponentStaging<'a> {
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
        files,
        registry_id: app.source.as_deref(),
        author: app.author.as_ref(),
    }
}
