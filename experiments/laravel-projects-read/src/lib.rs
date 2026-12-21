use std::net::IpAddr;

use acloud_core::{
    Error,
    access::{Access, TargetKind, decide, resolve_trust},
    instance::Instance,
    plugins::Plugins,
    projects::{IssueSummary, Projects},
};

const SCOPE: &str = "projects:issues:read";

#[derive(Clone)]
pub struct ProjectsRead {
    pub projects: Projects,
    pub instance: Instance,
    pub access: Access,
    pub approvals: Plugins,
}

pub enum ReadError {
    Denied,
    NotFound,
    Internal(Error),
}

impl From<Error> for ReadError {
    fn from(error: Error) -> Self {
        match error {
            Error::NotFound => Self::NotFound,
            other => Self::Internal(other),
        }
    }
}

impl ProjectsRead {
    pub async fn read_issue_from_host(
        &self,
        account_id: i64,
        plugin_id: &str,
        trusted_ingress_zone: Option<&str>,
        connection_ip: Option<IpAddr>,
        key: &str,
    ) -> Result<IssueSummary, ReadError> {
        let instance = self.instance.read().await?;
        if instance.disabled_apps.iter().any(|off| off == "projects") {
            return Err(ReadError::Denied);
        }

        let snapshot = self.access.snapshot().await?;
        let trust = resolve_trust(&snapshot, trusted_ingress_zone, None, connection_ip);
        if !decide(&snapshot, &trust, TargetKind::App, "projects").is_allowed()
            || !decide(&snapshot, &trust, TargetKind::Plugin, plugin_id).is_allowed()
        {
            return Err(ReadError::Denied);
        }

        let active = self
            .approvals
            .get_plugin(plugin_id)
            .await?
            .is_some_and(|plugin| plugin.enabled && plugin.status == "active");
        if !active
            || !self
                .approvals
                .list_grants(plugin_id)
                .await?
                .iter()
                .any(|grant| grant.scope == SCOPE && grant.resource == "*")
        {
            return Err(ReadError::Denied);
        }

        Ok(self.projects.issue_summary(account_id, key).await?)
    }
}

#[cfg(feature = "wasm-canary")]
pub mod wasm;
