use std::collections::HashMap;
use std::sync::{Arc, PoisonError};

use acloud_runtime::Absence;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::Serving;

impl Engine {
    pub(super) fn serving_now(&self) -> Option<Arc<Serving>> {
        self.serving
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn left_out_now(&self) -> HashMap<String, Absence> {
        let serving = self.serving_now();
        let left_out = serving.iter().flat_map(|serving| &serving.left_out);
        left_out
            .map(|(plugin, why)| (plugin.clone(), why.into()))
            .collect()
    }

    pub(super) fn has_newly_ready(&self, serving: &Serving) -> bool {
        !serving.left_out.is_empty()
            && serving.preparations_ended != self.runtime.preparations_ended()
    }

    pub(super) async fn take_in_newly_ready(&self) {
        let is_waiting = self
            .serving_now()
            .is_some_and(|serving| self.has_newly_ready(&serving));
        if !is_waiting {
            return;
        }
        match self.synchronize().await {
            Ok(_) | Err(RuntimeFailure::NotServing) => {}
            Err(error) => tracing::warn!(%error, "an app that is ready could not be taken in"),
        }
    }
}
