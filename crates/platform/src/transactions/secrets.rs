use acloud_rights::{Error as CapabilityError, Principal, Result as CapabilityResult};

use super::PlatformTransaction;
use crate::secrets::NewKey;

impl PlatformTransaction {
    pub async fn set_secret(
        &mut self,
        name: &str,
        value: &str,
        host: &str,
    ) -> CapabilityResult<()> {
        self.keep_secret(&NewKey {
            name,
            value,
            host,
            person: None,
        })
        .await
    }

    pub async fn set_secret_of_person(
        &mut self,
        name: &str,
        value: &str,
        host: &str,
    ) -> CapabilityResult<()> {
        let Principal::User(person) = self.invocation.principal else {
            return Err(CapabilityError::Denied);
        };
        self.keep_secret(&NewKey {
            name,
            value,
            host,
            person: Some(person),
        })
        .await
    }

    async fn keep_secret(&mut self, new: &NewKey<'_>) -> CapabilityResult<()> {
        let pending = self.pending.effects.iter();
        let pending = pending.filter(|one| one.sets_secret_of(new.person)).count();
        let effect = self
            .capabilities
            .secrets
            .sealed(&self.invocation, new, pending)
            .await?;
        self.emit(effect).await
    }

    pub async fn remove_secret(&mut self, name: &str) -> CapabilityResult<()> {
        self.emit(crate::secrets::removal(name)?).await
    }

    pub async fn has_secret(&mut self, name: &str) -> CapabilityResult<bool> {
        let pending = self.pending.effects.iter().rev();
        match pending.filter_map(|one| one.secret_state(name)).next() {
            Some(state) => Ok(state),
            None => self.capabilities.secrets.has(&self.invocation, name).await,
        }
    }
}
