use crate::confine::{Confinement, confine};

pub const UNCONFINED_NOTICE: &str = "unconfined: ";
pub const ALLOW_UNCONFINED: &str = "ACLOUD_ALLOW_UNCONFINED";
const SECONDS_TO_END: u64 = 5;
#[cfg(target_os = "linux")]
const BEFORE_THE_SERVER: &str = "1000";

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cpu_seconds: u64,
    pub address_space_bytes: u64,
}

pub fn enter(limits: Limits) -> Result<Option<String>, String> {
    enter_with_scratch(limits, &[])
}

pub fn enter_with_scratch(
    limits: Limits,
    scratch: &[&std::path::Path],
) -> Result<Option<String>, String> {
    go_first_when_memory_runs_out();
    limit_resources(limits);
    let confinement = confine(scratch);
    if scratch.is_empty() {
        open_nothing_more().map_err(|error| format!("sockets cannot be closed off: {error}"))?;
    }
    decide(confinement, allow_unconfined())
}

fn go_first_when_memory_runs_out() {
    #[cfg(target_os = "linux")]
    let _ = std::fs::write("/proc/self/oom_score_adj", BEFORE_THE_SERVER);
}

pub(crate) fn allow_unconfined() -> bool {
    std::env::var(ALLOW_UNCONFINED).is_ok_and(|value| value == "1")
}

fn decide(confinement: Confinement, allowed: bool) -> Result<Option<String>, String> {
    match confinement {
        Confinement::Enforced => Ok(None),
        Confinement::Unavailable(reason) if allowed => {
            Ok(Some(format!("{UNCONFINED_NOTICE}{reason}")))
        }
        Confinement::Unavailable(reason) => Err(format!(
            "confinement unavailable ({reason}); set {ALLOW_UNCONFINED}=1 to run without it"
        )),
    }
}

fn limit_resources(limits: Limits) {
    let _ = rlimit::setrlimit(
        rlimit::Resource::CPU,
        limits.cpu_seconds,
        limits.cpu_seconds + SECONDS_TO_END,
    );
    let _ = rlimit::setrlimit(rlimit::Resource::CORE, 0, 0);
    #[cfg(target_os = "linux")]
    let _ = rlimit::setrlimit(
        rlimit::Resource::AS,
        limits.address_space_bytes,
        limits.address_space_bytes,
    );
}

#[cfg(target_os = "linux")]
fn open_nothing_more() -> std::io::Result<()> {
    rlimit::setrlimit(rlimit::Resource::NOFILE, 0, 0)
}

#[cfg(not(target_os = "linux"))]
fn open_nothing_more() -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_confinement_is_fatal_unless_allowed() {
        let missing = || Confinement::Unavailable("no landlock".to_owned());
        assert!(decide(missing(), false).is_err());
        assert_eq!(
            decide(missing(), true),
            Ok(Some("unconfined: no landlock".to_owned()))
        );
        assert_eq!(decide(Confinement::Enforced, false), Ok(None));
    }
}
