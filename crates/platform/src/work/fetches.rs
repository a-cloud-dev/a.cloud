use acloud_core::servers::{Duty, HELP_AFTER_SECONDS, Part};

use super::delivery::MICROS;

pub(super) const HELP_AFTER: i64 = HELP_AFTER_SECONDS * MICROS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetches {
    pub(super) all_others: bool,
    pub(super) except: Vec<String>,
    pub(super) helped: Vec<String>,
}

impl Default for Fetches {
    fn default() -> Self {
        Self::of(&Duty::default())
    }
}

impl Fetches {
    pub fn of(duty: &Duty) -> Self {
        let all_others = duty.of_other_apps().jobs() > 0;
        let does = |part: Part| matches!(part, Part::Whole { .. } | Part::Shared { .. });
        let named = |is_meant: &dyn Fn(Part) -> bool| {
            let meant = duty.placed().filter(|(_, part)| is_meant(*part));
            meant.map(|(app, _)| app.to_owned()).collect()
        };
        Self {
            all_others,
            except: named(&|part| does(part) != all_others),
            helped: named(&|part| part == Part::Helps),
        }
    }

    pub fn helped(&self) -> &[String] {
        &self.helped
    }
}
