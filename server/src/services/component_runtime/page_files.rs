use acloud_platform::{BlobUpload, PluginBlob, PluginFile, Uploader};
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};
use acloud_runtime::{Caller, Identity};

use super::flight::Flight;
use crate::support::plugin_page::{PageAnswer, Source};

pub(super) fn uploader<'a>(plugin: &'a str, caller: &'a Caller) -> Option<Uploader<'a>> {
    let Identity::User(user) = &caller.identity else {
        return None;
    };
    Some(Uploader {
        tenant: caller.tenant.as_str(),
        plugin,
        user: user.parse().ok()?,
    })
}

impl Flight {
    pub(crate) async fn start_upload(
        &self,
        plugin: &str,
        caller: &Caller,
        name: &str,
        media_type: &str,
    ) -> CapabilityResult<BlobUpload> {
        let by = uploader(plugin, caller).ok_or(CapabilityError::Denied)?;
        self.engine()
            .services
            .capabilities
            .uploads
            .start(by, name, media_type)
            .await
    }

    pub(crate) async fn accept_upload(
        &self,
        plugin: &str,
        caller: &Caller,
        upload: BlobUpload,
    ) -> CapabilityResult<PluginBlob> {
        let by = uploader(plugin, caller).ok_or(CapabilityError::Denied)?;
        self.engine()
            .services
            .capabilities
            .uploads
            .accept(by, upload)
            .await
    }

    pub(crate) async fn unclaimed_uploads(
        &self,
        plugin: &str,
        caller: &Caller,
        ids: &[String],
    ) -> CapabilityResult<Vec<PluginBlob>> {
        let by = uploader(plugin, caller).ok_or(CapabilityError::Denied)?;
        self.engine()
            .services
            .capabilities
            .uploads
            .unclaimed(by, ids)
            .await
    }

    pub(crate) async fn kept_file(
        &self,
        plugin: &str,
        caller: &Caller,
        id: &str,
    ) -> CapabilityResult<Option<PluginFile>> {
        self.engine()
            .services
            .capabilities
            .blobs
            .kept(caller.tenant.as_str(), plugin, id)
            .await
    }

    pub(super) async fn warn_of_unkept(&self, plugin: &str, caller: &Caller, answer: &PageAnswer) {
        let PageAnswer::Page(shown) = answer else {
            return;
        };
        let named: Vec<&str> = shown
            .files
            .iter()
            .filter_map(|file| match &file.source {
                Source::Blob(id) => Some(id.as_str()),
                Source::File(_) => None,
            })
            .collect();
        if named.is_empty() {
            return;
        }
        let blobs = &self.engine().services.capabilities.blobs;
        let unkept = blobs.not_kept(caller.tenant.as_str(), plugin, &named).await;
        if unkept.is_ok_and(|unkept| !unkept.is_empty()) {
            tracing::warn!(
                target: "acloud::plugin",
                plugin,
                "a page may name only a blob the app keeps, the browser asks for it later"
            );
        }
    }
}
