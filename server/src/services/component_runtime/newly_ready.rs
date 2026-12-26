use std::sync::PoisonError;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::Serving;

impl Engine {
    pub(super) fn has_newly_ready(&self, serving: &Serving) -> bool {
        !serving.preparing.is_empty()
            && serving.preparations_ended != self.runtime.preparations_ended()
    }

    pub(super) async fn take_in_newly_ready(&self) {
        let is_waiting = self
            .serving
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|serving| self.has_newly_ready(serving));
        if !is_waiting {
            return;
        }
        match self.synchronize().await {
            Ok(_) | Err(RuntimeFailure::NotServing) => {}
            Err(error) => tracing::warn!(%error, "an app that is ready could not be taken in"),
        }
    }
}
