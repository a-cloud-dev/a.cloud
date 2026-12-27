use acloud_platform::Host;
use acloud_runtime::Caller;

use super::body::uploader;

struct Held {
    host: Host,
    plugin: String,
    caller: Caller,
    id: String,
}

pub(super) struct Upload(Option<Held>);

async fn discard(held: Held) {
    let discarded = async {
        let by = uploader(&held.plugin, &held.caller)?;
        held.host.uploads.discard(by, &held.id).await
    };
    if let Err(error) = discarded.await {
        tracing::warn!(%error, "cannot discard the body of a served request");
    }
}

impl Upload {
    pub(super) fn held(host: &Host, plugin: &str, caller: &Caller, id: &str) -> Self {
        Self(Some(Held {
            host: host.clone(),
            plugin: plugin.to_owned(),
            caller: caller.clone(),
            id: id.to_owned(),
        }))
    }

    pub(super) async fn release(mut self) {
        if let Some(held) = self.0.take()
            && let Err(error) = tokio::spawn(discard(held)).await
        {
            tracing::warn!(%error, "cannot wait for a discarded upload");
        }
    }
}

impl Drop for Upload {
    fn drop(&mut self) {
        if let Some(held) = self.0.take() {
            tokio::spawn(discard(held));
        }
    }
}
