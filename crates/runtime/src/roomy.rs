use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError, RwLock};

use crate::types::PluginId;

#[derive(Clone, Default)]
pub(crate) struct Roomy(Arc<RwLock<BTreeSet<Arc<str>>>>);

impl Roomy {
    pub(crate) fn has(&self, plugin: &PluginId) -> bool {
        let apps = self.0.read().unwrap_or_else(PoisonError::into_inner);
        apps.contains(plugin.as_str())
    }

    pub(crate) fn set(&self, apps: &BTreeSet<String>) -> BTreeSet<Arc<str>> {
        let apps = apps.iter().map(|app| Arc::from(app.as_str())).collect();
        let mut held = self.0.write().unwrap_or_else(PoisonError::into_inner);
        let changed = held.symmetric_difference(&apps).cloned().collect();
        *held = apps;
        changed
    }
}
