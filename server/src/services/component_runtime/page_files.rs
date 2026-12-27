use acloud_runtime::Caller;

use super::flight::Flight;
use crate::support::plugin_page::{PageAnswer, Source};

impl Flight {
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
