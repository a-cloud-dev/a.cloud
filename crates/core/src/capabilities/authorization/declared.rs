use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::declared_kinds;

const MAX_ACTIONS: usize = 16;

pub(super) struct Declared {
    actions: Vec<String>,
}

impl Declared {
    pub(super) fn actions(&self) -> &[String] {
        &self.actions
    }

    pub(super) fn require_known(&self, action: &str) -> CapabilityResult<()> {
        if self.actions.iter().any(|known| known == action) {
            Ok(())
        } else {
            Err(CapabilityError::Invalid(
                "an action that the plugin declares for this kind".into(),
            ))
        }
    }

    pub(super) fn require(&self, actions: &[String]) -> CapabilityResult<()> {
        let is_known = |action: &String| self.actions.contains(action);
        if (1..=MAX_ACTIONS).contains(&actions.len()) && actions.iter().all(is_known) {
            Ok(())
        } else {
            Err(CapabilityError::Invalid(
                "1 to 16 actions that the plugin declares for this kind".into(),
            ))
        }
    }
}

impl Capabilities {
    pub(super) async fn declared(
        &self,
        invocation: &Invocation,
        kind: &str,
    ) -> CapabilityResult<Declared> {
        declared_kinds(&self.db, &invocation.plugin, &invocation.digest)
            .await?
            .into_iter()
            .find(|found| found.kind == kind)
            .map(|found| Declared {
                actions: found.actions,
            })
            .ok_or_else(|| {
                CapabilityError::Invalid("the plugin does not declare this resource kind".into())
            })
    }
}
