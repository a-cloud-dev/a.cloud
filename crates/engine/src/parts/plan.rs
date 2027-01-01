use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use acloud_apps::PermanentPart;
use acloud_core::servers::Duty;
use acloud_runtime::{Absence, Service};

use super::{Entry, Phase};
use crate::running::Core;

pub(super) enum Change {
    Begin(Next),
    Replace(Next, Arc<Service>),
    Leave(Next, Arc<Service>),
}

pub(super) struct Next {
    pub(super) serial: u64,
    pub(super) plugin: String,
    pub(super) part: PermanentPart,
    pub(super) holders: Arc<AtomicUsize>,
}

fn are_same_doors(one: &PermanentPart, other: &PermanentPart) -> bool {
    one.epoch == other.epoch && one.ports == other.ports
}

impl Entry {
    fn next(&self, plugin: &str, part: &PermanentPart) -> Next {
        Next {
            serial: self.serial,
            plugin: plugin.to_owned(),
            part: part.clone(),
            holders: self.holders.clone(),
        }
    }

    fn change(
        &self,
        (plugin, part): (&str, &PermanentPart),
        (is_held, left_out): (bool, Option<&Absence>),
    ) -> Option<Change> {
        let is_new = part.digest != self.part.digest;
        let next = self.next(plugin, part);
        match &self.phase {
            Phase::Running(service) if !is_held => Some(Change::Leave(next, service.clone())),
            Phase::Running(service) if is_new => Some(Change::Replace(next, service.clone())),
            phase if is_new || phase.may_begin(left_out) => Some(Change::Begin(next)),
            _ => None,
        }
    }

    fn is_staying(&self, wanted: Option<&PermanentPart>, is_held: bool) -> bool {
        let is_open = self.is_changing || matches!(self.phase, Phase::Running(_));
        wanted.is_some_and(|part| are_same_doors(part, &self.part)) && (is_held || is_open)
    }
}

impl Core {
    pub(super) fn planned(
        &self,
        mut wanted: HashMap<String, PermanentPart>,
        duty: &Duty,
    ) -> (Vec<Entry>, Vec<Change>) {
        let left_out = self.left_out_now();
        let mut entries = self.parts.entries();
        let leaving = entries.extract_if(|plugin, entry| {
            !entry.is_staying(wanted.get(plugin), duty.holds_ports_of(plugin))
        });
        let gone = leaving.map(|(_, entry)| entry).collect();
        let mut changes = Vec::new();
        for (plugin, entry) in entries.iter_mut() {
            let holders = duty.holders_of_ports(plugin);
            entry.holders.store(holders, Ordering::Relaxed);
            let Some(part) = wanted.get(plugin).filter(|_| !entry.is_changing) else {
                continue;
            };
            let standing = (duty.holds_ports_of(plugin), left_out.get(plugin));
            if let Some(change) = entry.change((plugin, part), standing) {
                entry.is_changing = true;
                changes.push(change);
            }
        }
        wanted.retain(|plugin, _| !entries.contains_key(plugin) && duty.holds_ports_of(plugin));
        for (plugin, part) in wanted {
            let entry = Entry {
                serial: self.parts.serial.fetch_add(1, Ordering::Relaxed),
                holders: Arc::new(AtomicUsize::new(duty.holders_of_ports(&plugin))),
                phase: Phase::Starting,
                is_changing: true,
                part,
            };
            changes.push(Change::Begin(entry.next(&plugin, &entry.part)));
            entries.insert(plugin, entry);
        }
        (gone, changes)
    }
}
