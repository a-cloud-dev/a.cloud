use std::sync::Arc;

use super::Runtime;
use crate::{
    error::{Error, Result},
    pool::Loaded,
    service::{PART, Replacement, Service, ServiceLimits, ServiceSpec},
    shape::incompatible,
    types::{GenerationId, PluginId},
};

impl Runtime {
    pub async fn start_service(
        &self,
        generation: &GenerationId,
        plugin: &PluginId,
        spec: ServiceSpec,
    ) -> Result<Service> {
        let loaded = self.part(generation, plugin)?;
        Service::start(self.core.clone(), loaded, spec).await
    }

    pub async fn replace_service(
        &self,
        service: &Service,
        generation: &GenerationId,
        plugin: &PluginId,
        next: Replacement,
    ) -> Result<()> {
        let loaded = self.part(generation, plugin)?;
        service.replace(loaded, next).await
    }

    pub async fn try_service(
        &self,
        generation: &GenerationId,
        plugin: &PluginId,
        limits: ServiceLimits,
    ) -> Result<()> {
        let loaded = self.part(generation, plugin)?;
        Service::begins(self.core.clone(), loaded, limits).await
    }

    fn part(&self, generation: &GenerationId, plugin: &PluginId) -> Result<Arc<Loaded>> {
        let admitted = self.admit(generation)?;
        let member = admitted
            .data
            .members
            .get(plugin)
            .ok_or_else(|| Error::Unavailable(format!("{plugin} is not active")))?;
        member
            .loaded
            .shape
            .export(PART)
            .ok_or_else(|| incompatible(format!("{plugin} has no permanent part")))?;
        Ok(member.loaded.clone())
    }
}
