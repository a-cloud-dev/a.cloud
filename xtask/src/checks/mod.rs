mod agents;
mod app_door;
mod app_logic;
mod apps;
mod boundaries;
mod browser_waits;
mod comments;
pub mod compat;
mod contract;
mod core_roots;
mod dialers;
mod documents;
mod escapes;
mod feature_map;
mod hygiene;
mod inertia;
mod laravel;
mod licences;
mod plugin_setup;
mod pools;
mod radius;
mod release_version;
mod rights_doors;
mod secrets;
mod site_menu;
mod size;
mod tables;
mod test_programs;
mod test_tables;
mod trail;
mod trail_words;
mod unsafe_code;
mod vendored;
mod web_hooks;

use crate::error::{Error, Result};
use crate::repo::Repo;
use crate::report::Findings;

pub struct Check {
    pub name: &'static str,
    pub run: fn(&Repo) -> Result<Findings>,
}

pub const ALL: &[Check] = &[
    Check {
        name: "boundaries",
        run: boundaries::run,
    },
    Check {
        name: "tables",
        run: tables::run,
    },
    Check {
        name: "apps",
        run: apps::run,
    },
    Check {
        name: "agents",
        run: agents::run,
    },
    Check {
        name: "comments",
        run: comments::run,
    },
    Check {
        name: "size",
        run: size::run,
    },
    Check {
        name: "site-menu",
        run: site_menu::run,
    },
    Check {
        name: "escape-hatches",
        run: escapes::run,
    },
    Check {
        name: "contract",
        run: contract::run,
    },
    Check {
        name: "trail",
        run: trail::run,
    },
    Check {
        name: "core-roots",
        run: core_roots::run,
    },
    Check {
        name: "laravel",
        run: laravel::run,
    },
    Check {
        name: "inertia",
        run: inertia::run,
    },
    Check {
        name: "radius",
        run: radius::run,
    },
    Check {
        name: "licences",
        run: licences::run,
    },
    Check {
        name: "web-hooks",
        run: web_hooks::run,
    },
    Check {
        name: "app-logic",
        run: app_logic::run,
    },
    Check {
        name: "documents",
        run: documents::run,
    },
    Check {
        name: "feature-map",
        run: feature_map::run,
    },
    Check {
        name: "nextcloud-compat",
        run: compat::run,
    },
    Check {
        name: "release-version",
        run: release_version::run,
    },
    Check {
        name: "secrets",
        run: secrets::run,
    },
    Check {
        name: "browser-waits",
        run: browser_waits::run,
    },
    Check {
        name: "test-programs",
        run: test_programs::run,
    },
    Check {
        name: "test-tables",
        run: test_tables::run,
    },
    Check {
        name: "vendored",
        run: vendored::run,
    },
    Check {
        name: "hygiene",
        run: hygiene::run,
    },
    Check {
        name: "dialers",
        run: dialers::run,
    },
    Check {
        name: "pools",
        run: pools::run,
    },
    Check {
        name: "unsafe-code",
        run: unsafe_code::run,
    },
];

pub const PLUGIN: &[Check] = &[
    Check {
        name: "setup",
        run: plugin_setup::run,
    },
    Check {
        name: "tables",
        run: tables::run,
    },
    Check {
        name: "comments",
        run: comments::run,
    },
    Check {
        name: "size",
        run: size::run_plugin,
    },
    Check {
        name: "escape-hatches",
        run: escapes::run,
    },
    Check {
        name: "radius",
        run: radius::run_plugin,
    },
    Check {
        name: "secrets",
        run: secrets::run,
    },
    Check {
        name: "hygiene",
        run: hygiene::run,
    },
];

pub fn rules(name: Option<&str>) -> Result<&'static [Check]> {
    match name {
        None => Ok(ALL),
        Some("plugin") => Ok(PLUGIN),
        Some(other) => Err(Error::new(format!(
            "unknown rules `{other}`; available: plugin"
        ))),
    }
}

pub fn find(checks: &'static [Check], name: &str) -> Option<&'static Check> {
    checks.iter().find(|check| check.name == name)
}

pub fn names(checks: &'static [Check]) -> Vec<&'static str> {
    checks.iter().map(|check| check.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_has_a_unique_name_and_can_be_found() {
        for checks in [ALL, PLUGIN] {
            let names = names(checks);
            let mut sorted = names.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), names.len());
        }
        assert!(find(ALL, "contract").is_some());
        assert!(find(PLUGIN, "contract").is_none());
        assert!(find(ALL, "nope").is_none());
        assert!(rules(Some("nope")).is_err());
    }
}
