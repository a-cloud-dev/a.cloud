use futures_util::StreamExt;

use crate::capabilities::{
    BlobUpload, CallBlobs, Capabilities, CapabilityError, CapabilityResult, Invocation, PluginBlob,
};

impl Capabilities {
    pub async fn chat_open_media(
        &self,
        invocation: &Invocation,
        uri: &str,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let (user, chat) = self.chatter(invocation).await?;
        let id = uri
            .strip_prefix("mxc://")
            .and_then(|rest| rest.split_once('/'))
            .map(|(_, id)| id)
            .ok_or(CapabilityError::NotFound)?;
        if !chat.store.media_visible_to(user, id).await? {
            return Err(CapabilityError::NotFound);
        }
        let media = chat.store.media(id).await?;
        let name = media.filename.clone().unwrap_or_else(|| "file".to_owned());
        let mut upload = BlobUpload::start(&name, &media.content_type)?;
        let size = media.size.unsigned_abs();
        let mut stream = chat.store.read_media(&media, 0, size).await?;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| {
                tracing::error!(%error, "a chat file cannot be read");
                CapabilityError::Unavailable
            })?;
            upload.write(&chunk).await?;
        }
        self.finish_upload(invocation, upload, call).await
    }
}
