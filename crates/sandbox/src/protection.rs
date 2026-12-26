use crate::enter::allow_unconfined;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Complete,
    WithoutSignals,
    WithoutFilesAndSignals,
    Refused,
    Missing,
}

impl Protection {
    pub fn of_this_kernel() -> Self {
        Self::of(landlock_covers, allow_unconfined())
    }

    fn of(covers: impl Fn(Reach) -> bool, is_unconfined_allowed: bool) -> Self {
        if covers(Reach::Signals) {
            Self::Complete
        } else if covers(Reach::Truncation) {
            Self::WithoutSignals
        } else if covers(Reach::Files) {
            Self::WithoutFilesAndSignals
        } else if is_unconfined_allowed {
            Self::Missing
        } else {
            Self::Refused
        }
    }

    pub const fn lack(self) -> Option<&'static str> {
        match self {
            Self::Complete => None,
            Self::WithoutSignals => Some(
                "this kernel is older than 6.12: a harmful file that takes over the program \
                 for previews could end the server, but neither read files nor change what is in them",
            ),
            Self::WithoutFilesAndSignals => Some(
                "this kernel is older than 6.2: a harmful file that takes over the program \
                 for previews could end the server and empty its files, but not read them",
            ),
            Self::Refused => Some(
                "this kernel has no Landlock: there are no previews and no search inside PDF \
                 and Office files",
            ),
            Self::Missing => Some(
                "this kernel has no Landlock and ACLOUD_ALLOW_UNCONFINED=1 is set: a harmful \
                 file that takes over the program for previews could delete the files of the \
                 server and take over the server",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reach {
    Files,
    Truncation,
    Signals,
}

#[cfg(target_os = "linux")]
fn landlock_covers(reach: Reach) -> bool {
    use landlock::{AccessFs, CompatLevel, Compatible, Ruleset, RulesetAttr, Scope};

    let strict = Ruleset::default().set_compatibility(CompatLevel::HardRequirement);
    match reach {
        Reach::Files => strict.handle_access(AccessFs::ReadFile).is_ok(),
        Reach::Truncation => strict.handle_access(AccessFs::Truncate).is_ok(),
        Reach::Signals => strict.scope(Scope::Signal).is_ok(),
    }
}

#[cfg(not(target_os = "linux"))]
fn landlock_covers(_reach: Reach) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kernel_is_told_apart_by_what_it_lacks() {
        let kernel = |newest: Reach| move |reach: Reach| reach <= newest;

        let of = |newest| Protection::of(kernel(newest), false);
        assert_eq!(of(Reach::Signals), Protection::Complete);
        assert_eq!(of(Reach::Truncation), Protection::WithoutSignals);
        assert_eq!(of(Reach::Files), Protection::WithoutFilesAndSignals);
        assert_eq!(Protection::of(|_| false, false), Protection::Refused);
        assert_eq!(Protection::of(|_| false, true), Protection::Missing);
        assert_eq!(Protection::Complete.lack(), None);
    }
}
