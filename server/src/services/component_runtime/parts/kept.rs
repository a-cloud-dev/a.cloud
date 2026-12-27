use acloud_core::Cloud;
use acloud_core::health::{Check, Status};
use acloud_plugins::KEPT_PORTS;

use super::{Entry, Parts};
use crate::services::component_runtime::engine::Engine;

const ID: &str = "appPorts";

impl Parts {
    pub(super) fn is_kept(&self, port: i32) -> bool {
        u16::try_from(port)
            .is_ok_and(|port| self.kept_ports.contains(&port) || KEPT_PORTS.contains(&port))
    }

    pub(super) fn kept_port_of(&self, entry: &Entry) -> Option<i32> {
        let mut ports = entry.part.ports.iter().map(|port| port.port);
        ports.find(|port| self.is_kept(*port))
    }

    fn refused(&self) -> Vec<(String, i32)> {
        let entries = self.entries();
        let kept = entries.iter().filter_map(|(plugin, entry)| {
            let port = self.kept_port_of(entry)?;
            Some((plugin.clone(), port))
        });
        kept.collect()
    }
}

impl Engine {
    pub(in crate::services::component_runtime) fn refused_ports(
        &self,
    ) -> (Cloud, Vec<(String, i32)>) {
        (self.cloud.clone(), self.parts.refused())
    }
}

pub(in crate::services::component_runtime) async fn ports_check(
    (cloud, refused): (Cloud, Vec<(String, i32)>),
    language: &str,
) -> Option<Check> {
    let mut found = Vec::new();
    for (plugin, port) in refused {
        let name = match cloud.connection().await {
            Ok(mut c) => acloud_apps::shown_name(&mut c, &plugin, language)
                .await
                .ok(),
            Err(_) => None,
        };
        found.push(format!("{} ({port})", name.flatten().unwrap_or(plugin)));
    }
    found.sort();
    let facts = vec![("error", found.join(", "))];
    (!found.is_empty()).then(|| Check::new(ID, Status::Error, facts))
}
