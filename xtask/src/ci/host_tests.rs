use super::*;
use crate::ci::plan::STEP;

const MAC: Host = Host {
    linux: false,
    landlock: false,
    desktop_vm: false,
    container: false,
};
const LINUX: Host = Host {
    linux: true,
    landlock: true,
    desktop_vm: false,
    container: false,
};
const DOCKER_DESKTOP: Host = Host {
    linux: true,
    landlock: false,
    desktop_vm: true,
    container: true,
};

fn sandboxed() -> Step {
    Step {
        runs_sandboxed_children: true,
        ..STEP
    }
}

#[test]
fn only_a_positive_abi_counts_as_landlock() {
    assert!(has_landlock(Some("7")));
    assert!(!has_landlock(Some("-1")));
    assert!(!has_landlock(Some("0")));
    assert!(!has_landlock(None));
}

#[test]
fn children_run_unconfined_only_without_landlock_and_only_where_a_step_needs_it() {
    let opt_out = Some(("ACLOUD_ALLOW_UNCONFINED", "1"));
    assert_eq!(MAC.opt_out(&sandboxed()), opt_out);
    assert_eq!(DOCKER_DESKTOP.opt_out(&sandboxed()), opt_out);
    assert_eq!(LINUX.opt_out(&sandboxed()), None);
    assert_eq!(MAC.opt_out(&STEP), None);
}

#[test]
fn a_linux_host_with_landlock_runs_every_test_and_reports_no_gap() {
    assert!(LINUX.test_filters(&sandboxed()).is_empty());
    assert!(LINUX.gaps(&[Group::App]).is_empty());
}

#[test]
fn the_desktop_vm_skips_confinement_and_the_stall_test_and_says_so() {
    let filters = DOCKER_DESKTOP.test_filters(&sandboxed());
    assert_eq!(filters.first(), Some(&"--"));
    assert!(filters.contains(&STALL_TEST));
    assert!(filters.contains(&CONFINEMENT_TESTS[0]));
    assert!(DOCKER_DESKTOP.test_filters(&STEP).is_empty());
    let names: Vec<String> = DOCKER_DESKTOP
        .gaps(&[Group::App])
        .into_iter()
        .map(|o| o.name)
        .collect();
    assert_eq!(names, ["landlock confinement", "large stall test"]);
}

#[test]
fn linux_only_steps_say_why_they_cannot_run() {
    let tex = Step {
        linux_only: true,
        ..STEP
    };
    assert_eq!(LINUX.unavailable(&tex), None);
    assert!(MAC.unavailable(&tex).unwrap().contains("Linux"));
    assert!(
        DOCKER_DESKTOP
            .unavailable(&tex)
            .unwrap()
            .contains("Landlock")
    );
    let confined_container = Host {
        container: true,
        ..LINUX
    };
    assert_eq!(confined_container.unavailable(&tex), None);
}
