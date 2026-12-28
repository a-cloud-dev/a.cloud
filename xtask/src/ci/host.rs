use crate::ci::container::MARKER_VARIABLE;
use crate::ci::env::{ALLOW_UNCONFINED, Env};
use crate::ci::plan::{Group, Step};
use crate::ci::schedule::{Outcome, Status};

const LANDLOCK_PROBE: &str = "import ctypes;print(ctypes.CDLL(None).syscall(444, None, 0, 1))";
const MACOS_GAPS: &[(&str, &str)] = &[
    (
        "landlock confinement",
        "macOS has none; test steps ran sandboxed children unconfined (ACLOUD_ALLOW_UNCONFINED=1)",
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
        Self {
            linux,
            landlock: has_landlock(probe.as_deref()),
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

    pub fn gaps(&self, groups: &[Group]) -> Vec<Outcome> {
        if !groups.contains(&Group::App) {
            return Vec::new();
        }
        let mut gaps: Vec<(&str, &str)> = Vec::new();
        if !self.linux {
            gaps.extend_from_slice(MACOS_GAPS);
        } else if !self.landlock {
            gaps.push((
                "landlock confinement",
                "this kernel offers no Landlock; sandboxed children ran unconfined and the confinement tests fail",
            ));
        }
        gaps.into_iter()
            .map(|(name, why)| Outcome::without_run(name, Status::NotCovered, why))
            .collect()
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
