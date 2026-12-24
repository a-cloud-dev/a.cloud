use acloud_core::capabilities::{BlobUpload, CapabilityResult, PluginBlob, PluginFile, Uploader};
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
    pub(crate) fn start_upload(
        &self,
        name: &str,
        media_type: &str,
    ) -> CapabilityResult<BlobUpload> {
        self.engine()
            .services
            .capabilities
            .start_upload(name, media_type)
    }

    pub(crate) async fn accept_upload(
        &self,
        plugin: &str,
        caller: &Caller,
        upload: BlobUpload,
    ) -> CapabilityResult<PluginBlob> {
        let by =
            uploader(plugin, caller).ok_or(acloud_core::capabilities::CapabilityError::Denied)?;
        self.engine()
            .services
            .capabilities
            .accept_upload(by, upload)
            .await
    }

    pub(crate) async fn unclaimed_uploads(
        &self,
        plugin: &str,
        caller: &Caller,
        ids: &[String],
    ) -> CapabilityResult<Vec<PluginBlob>> {
        let by =
            uploader(plugin, caller).ok_or(acloud_core::capabilities::CapabilityError::Denied)?;
        self.engine()
            .services
            .capabilities
            .unclaimed_uploads(by, ids)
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
            .kept_file(caller.tenant.as_str(), plugin, id)
            .await
    }
}
