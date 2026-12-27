use acloud_core::health::{Check, Status};
use acloud_runtime::{Absence, Service, ServiceState};

use super::{Parts, Phase};
use crate::services::component_runtime::flight::told;

const ID: &str = "connections";
const CERTIFICATE_ID: &str = "appCertificate";
const NEVER: &str = "none";

fn work_that_fails(service: &Service) -> Option<(Status, String)> {
    let found = service.troubles();
    let texts: Vec<String> = found
        .into_iter()
        .map(|(name, text)| format!("{name}: {text}"))
        .collect();
    (!texts.is_empty()).then(|| (Status::Warning, texts.join("; ")))
}

fn trouble(phase: &Phase) -> Option<(Status, String)> {
    let service = match phase {
        Phase::Starting => return None,
        Phase::LeftOut(why) => {
            let status = match why {
                Absence::Preparing => Status::Warning,
                Absence::NeedsUpdate | Absence::Refused => Status::Error,
            };
            return Some((status, format!("this app {}", told(*why))));
        }
        Phase::Failed { reason, .. } => return Some((Status::Error, reason.clone())),
        Phase::Running(service) => service,
    };
    match service.state() {
        ServiceState::Off { reason } => Some((Status::Error, reason)),
        ServiceState::Pausing { reason, .. } => Some((Status::Warning, reason)),
        ServiceState::Running => work_that_fails(service),
        ServiceState::Starting | ServiceState::Stopped => None,
    }
}

fn cloud_host(public_url: &str) -> Option<String> {
    let url = url::Url::parse(public_url).ok()?;
    url.host_str().map(str::to_owned)
}

impl Parts {
    pub(in crate::services::component_runtime) fn certificate_check(&self) -> Option<Check> {
        let is_encrypting = self.entries().values().any(|entry| {
            let mut ports = entry.part.ports.iter();
            ports.any(|port| port.encryption != NEVER)
        });
        let host = cloud_host(&self.public_url)
            .filter(|host| is_encrypting && self.certificate.is_also_for(host))?;
        Some(Check::new(
            CERTIFICATE_ID,
            Status::Warning,
            vec![("host", host)],
        ))
    }

    pub(in crate::services::component_runtime) fn check(&self) -> Option<Check> {
        let entries = self.entries();
        if entries.is_empty() {
            return None;
        }
        let apps = ("apps", entries.len().to_string());
        let mut found: Vec<(Status, String)> = entries
            .iter()
            .filter(|(_, entry)| self.kept_port_of(entry).is_none())
            .filter_map(|(plugin, entry)| {
                let (status, reason) = trouble(&entry.phase)?;
                Some((status, format!("{plugin}: {reason}")))
            })
            .collect();
        drop(entries);
        found.sort_by(|one, other| one.1.cmp(&other.1));
        if found.is_empty() {
            return Some(Check::new(ID, Status::Ok, vec![apps]));
        }
        let is_down = found.iter().any(|(status, _)| *status == Status::Error);
        let reasons: Vec<String> = found.into_iter().map(|(_, reason)| reason).collect();
        let status = if is_down {
            Status::Error
        } else {
            Status::Warning
        };
        Some(Check::new(
            ID,
            status,
            vec![apps, ("error", reasons.join("; "))],
        ))
    }
}
