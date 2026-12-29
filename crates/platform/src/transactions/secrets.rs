use acloud_rights::{Error as CapabilityError, Principal, Result as CapabilityResult};

use super::PlatformTransaction;
use crate::secrets::{Before, NewKey, of_another};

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
        let effects = &self.pending.effects;
        let last = effects
            .iter()
            .rev()
            .find_map(|one| one.secret_state(new.name).map(|is_set| (one, is_set)));
        if last.is_some_and(|(one, is_set)| is_set && !one.sets_secret_of(new.person)) {
            return Err(of_another());
        }
        let of_owner = effects.iter().filter(|one| one.sets_secret_of(new.person));
        let before = Before {
            set: of_owner.count(),
            is_removed: last.is_some(),
        };
        let effect = self
            .capabilities
            .secrets
            .sealed(&self.invocation, new, &before)
            .await?;
        self.emit(effect).await
    }

    pub async fn remove_secret(&mut self, name: &str) -> CapabilityResult<()> {
        let secrets = &self.capabilities.secrets;
        let effect = secrets.removal(&self.invocation, name).await?;
        self.emit(effect).await
    }

    pub async fn has_secret(&mut self, name: &str) -> CapabilityResult<bool> {
        let pending = self.pending.effects.iter().rev();
        match pending.filter_map(|one| one.secret_state(name)).next() {
            Some(state) => Ok(state),
            None => self.capabilities.secrets.has(&self.invocation, name).await,
        }
    }
}
