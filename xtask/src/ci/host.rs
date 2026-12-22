use crate::ci::container::MARKER_VARIABLE;
use crate::ci::env::{ALLOW_UNCONFINED, Env};
use crate::ci::plan::{Group, Step};
use crate::ci::schedule::{Outcome, Status};

const LANDLOCK_PROBE: &str = "import ctypes;print(ctypes.CDLL(None).syscall(444, None, 0, 1))";
const STALL_TEST: &str = "stalled_transfers_neither_exhaust_threads_nor_memory";
const CONFINEMENT_TESTS: &[&str] = &[
    "a_confined_process_cannot_open_any_file_or_connect",
    "a_scratch_folder_stays_writable_and_nothing_else_does",
];
const MACOS_GAPS: &[(&str, &str)] = &[
    (
        "large stall test",
        "never on macOS: it exhausts the network buffers",
    ),
    (
        "landlock confinement",
        "macOS has none; test steps ran sandboxed children unconfined (ACLOUD_ALLOW_UNCONFINED=1)",
    ),
    (
        "im_01 memory under floods",
        "acloud-mail imap strict::im_01_floods_do_not_grow_the_process_memory reads /proc/self/statm",
    ),
    (
        "au_05 lockout per address",
        "acloud-mail smtp smtp_auth::au_05_failures_from_one_address_do_not_lock_the_account_for_another binds 127.0.0.2",
    ),
    (
        "linux-only code",
        "cfg(target_os = \"linux\") paths are neither linted nor tested here",
    ),
];

#[derive(Clone, Copy, Debug)]
pub struct Host {
    pub linux: bool,
    pub landlock: bool,
    pub desktop_vm: bool,
    pub container: bool,
}

pub fn has_landlock(probe_answer: Option<&str>) -> bool {
    probe_answer
        .and_then(|answer| answer.parse::<i64>().ok())
        .is_some_and(|abi| abi >= 1)
}

impl Host {
    pub fn detect(env: &Env) -> Self {
        let linux = cfg!(target_os = "linux");
        let probe = linux
            .then(|| env.output_line("python3", &["-c", LANDLOCK_PROBE]))
            .flatten();
        let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        Self {
            linux,
            landlock: has_landlock(probe.as_deref()),
            desktop_vm: release.contains("linuxkit"),
            container: env.get(MARKER_VARIABLE).is_some(),
        }
    }

    pub fn unavailable(&self, step: &Step) -> Option<&'static str> {
        if !step.linux_only {
            return None;
        }
        if !self.linux {
            Some("needs a Linux host")
        } else if !self.landlock {
            Some("needs Landlock, which this kernel does not offer")
        } else {
            None
        }
    }

    pub fn opt_out(&self, step: &Step) -> Option<(&'static str, &'static str)> {
        (step.runs_sandboxed_children && !self.landlock).then_some((ALLOW_UNCONFINED, "1"))
    }

    pub fn test_filters(&self, step: &Step) -> Vec<&'static str> {
        if !step.runs_sandboxed_children || !self.linux {
            return Vec::new();
        }
        let mut skipped = Vec::new();
        if !self.landlock {
            skipped.extend_from_slice(CONFINEMENT_TESTS);
        }
        if self.desktop_vm {
            skipped.push(STALL_TEST);
        }
        if skipped.is_empty() {
            return Vec::new();
        }
        std::iter::once("--")
            .chain(skipped.into_iter().flat_map(|name| ["--skip", name]))
            .collect()
    }

    pub fn gaps(&self, groups: &[Group]) -> Vec<Outcome> {
        if !groups.contains(&Group::App) {
            return Vec::new();
        }
        let mut gaps: Vec<(&str, &str)> = Vec::new();
        if !self.linux {
            gaps.extend_from_slice(MACOS_GAPS);
        } else {
            if !self.landlock {
                gaps.push((
                    "landlock confinement",
                    "this kernel offers no Landlock; confinement tests were skipped and sandboxed children ran unconfined",
                ));
            }
            if self.desktop_vm {
                gaps.push((
                    "large stall test",
                    "never in the Docker Desktop VM: it exhausts the network buffers",
                ));
            }
        }
        gaps.into_iter()
            .map(|(name, why)| Outcome::without_run(name, Status::NotCovered, why))
            .collect()
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
