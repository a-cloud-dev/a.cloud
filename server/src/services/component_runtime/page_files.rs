use acloud_platform::{BlobUpload, PluginBlob, PluginFile, Uploader};
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};
use acloud_runtime::{Caller, Identity};

use super::flight::Flight;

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
}
