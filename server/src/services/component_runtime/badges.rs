use std::collections::BTreeMap;
use std::time::Duration;

use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, LivePage};
use acloud_runtime::{Caller, Val};
use futures_util::future::join_all;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use super::agenda::SHELL_INTERFACE;
use super::engine::Endpoint;
use super::failure::RuntimeFailure;
use super::flight::Flight;

const BADGE_FUNCTION: &str = "badge";
const ANSWERS_WITHIN: Duration = Duration::from_secs(1);

fn count(results: &[Val]) -> Option<u32> {
    let [Val::Result(Ok(Some(value)))] = results else {
        return None;
    };
    match value.as_ref() {
        Val::U32(count) => Some(*count),
        _ => None,
    }
}

impl Flight {
    pub(crate) async fn counting(&self) -> Result<Vec<String>, RuntimeFailure> {
        let lease = self.lease().await?;
        Ok(lease.serving.shell_plugins.iter().cloned().collect())
    }

    pub(crate) async fn badges(
        &self,
        caller: &Caller,
        only: Option<&str>,
    ) -> Result<BTreeMap<String, u32>, RuntimeFailure> {
        let counting = self.counting().await?;
        let pages = self
            .engine()
            .cloud
            .plugins
            .assets
            .pages(DEFAULT_COMPONENT_SCOPE)
            .await?;
        let asked = pages.iter().filter(|page| {
            counting.contains(&page.plugin) && only.is_none_or(|plugin| plugin == page.plugin)
        });
        let answers = join_all(asked.map(|page| self.badge(caller, page))).await;
        Ok(answers.into_iter().flatten().collect())
    }

    async fn badge(&self, caller: &Caller, page: &LivePage) -> Option<(String, u32)> {
        if !self.may_open(caller, page).await {
            return None;
        }
        let asked = timeout(ANSWERS_WITHIN, self.ask(caller, &page.plugin)).await;
        let shown = match asked {
            Ok(Ok(count)) => count,
            Ok(Err(error)) => {
                tracing::warn!(plugin = %page.plugin, ?error, "no number for the app");
                0
            }
            Err(_) => {
                tracing::warn!(plugin = %page.plugin, "the app took too long to count");
                0
            }
        };
        Some((page.plugin.clone(), shown))
    }

    async fn ask(&self, caller: &Caller, plugin: &str) -> Result<u32, RuntimeFailure> {
        let lease = self.lease().await?;
        let endpoint = Endpoint {
            interface: SHELL_INTERFACE,
            function: BADGE_FUNCTION,
            missing: "no number",
            exported: true,
            value_bytes: None,
            timeout: ANSWERS_WITHIN,
        };
        let cancel = CancellationToken::new();
        let nothing = (Vec::new(), Vec::new());
        let results = self
            .engine()
            .call(&lease, plugin, endpoint, caller.clone(), nothing, cancel)
            .await?;
        count(&results).ok_or(RuntimeFailure::Malformed)
    }
}
