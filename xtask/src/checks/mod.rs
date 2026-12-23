mod apitypes;
mod boundaries;
mod comments;
pub mod compat;
mod contract;
mod contract_types;
mod escapes;
mod feature_map;
mod hygiene;
mod inertia;
mod laravel;
mod laravel_extractors;
mod laravel_inputs;
mod manifests;
mod paths;
mod radius;
mod routes_toml;
mod secrets;
mod server_routes;
mod size;
mod test_programs;
mod tests_ref;
mod vendored;

use crate::error::Result;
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
        name: "comments",
        run: comments::run,
    },
    Check {
        name: "size",
        run: size::run,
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
        name: "feature-map",
        run: feature_map::run,
    },
    Check {
        name: "nextcloud-compat",
        run: compat::run,
    },
    Check {
        name: "secrets",
        run: secrets::run,
    },
    Check {
        name: "test-programs",
        run: test_programs::run,
    },
    Check {
        name: "vendored",
        run: vendored::run,
    },
    Check {
        name: "hygiene",
        run: hygiene::run,
    },
];

pub fn find(name: &str) -> Option<&'static Check> {
    ALL.iter().find(|check| check.name == name)
}

pub fn names() -> Vec<&'static str> {
    ALL.iter().map(|check| check.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_check_has_a_unique_name_and_can_be_found() {
        let names = names();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert!(find("contract").is_some());
        assert!(find("nope").is_none());
    }
}
