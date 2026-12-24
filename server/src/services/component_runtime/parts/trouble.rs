use acloud_core::health::{Check, Status};
use acloud_runtime::ServiceState;

use super::{Parts, Phase};

const ID: &str = "connections";

fn trouble(phase: &Phase) -> Option<(Status, String)> {
    let state = match phase {
        Phase::Starting => return None,
        Phase::Failed { reason, .. } => return Some((Status::Error, reason.clone())),
        Phase::Running(service) => service.state(),
    };
    match state {
        ServiceState::Off { reason } => Some((Status::Error, reason)),
        ServiceState::Pausing { reason, .. } => Some((Status::Warning, reason)),
        ServiceState::Starting | ServiceState::Running | ServiceState::Stopped => None,
    }
}

impl Parts {
    pub(in crate::services::component_runtime) fn check(&self) -> Option<Check> {
        let entries = self.entries();
        if entries.is_empty() {
            return None;
        }
        let apps = ("apps", entries.len().to_string());
        let mut found: Vec<(Status, String)> = entries
            .iter()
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
