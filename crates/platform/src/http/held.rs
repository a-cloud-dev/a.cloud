use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use acloud_rights::{Call as Invocation, Error as CapabilityError};

type App = (String, String);

#[derive(Default)]
pub(super) struct Held(Mutex<HashMap<App, usize>>);

pub(super) struct Share<'a> {
    held: &'a Held,
    app: App,
    size: usize,
}

impl Held {
    pub(super) fn share(&self, invocation: &Invocation) -> Share<'_> {
        Share {
            held: self,
            app: (invocation.tenant.clone(), invocation.plugin.clone()),
            size: 0,
        }
    }

    fn apps(&self) -> MutexGuard<'_, HashMap<App, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Share<'_> {
    pub(super) fn grow(&mut self, by: usize, limit: usize) -> Result<(), CapabilityError> {
        let mut apps = self.held.apps();
        let used = apps.entry(self.app.clone()).or_default();
        if used.saturating_add(by) > limit {
            return Err(CapabilityError::Limit(
                "the answers this app is reading at once are too large".into(),
            ));
        }
        *used += by;
        self.size += by;
        Ok(())
    }
}

impl Drop for Share<'_> {
    fn drop(&mut self) {
        let mut apps = self.held.apps();
        if let Some(used) = apps.get_mut(&self.app) {
            *used -= self.size;
            if *used == 0 {
                apps.remove(&self.app);
            }
        }
    }
}
