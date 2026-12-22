use super::*;
use crate::ci::plan::{Lane, STEP};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

fn passing_unless(failing: &'static str) -> impl Fn(&Step) -> Outcome + Sync {
    move |step| {
        let status = if step.name == failing {
            Status::Failed
        } else {
            Status::Passed
        };
        Outcome::without_run(step.name, status, "")
    }
}

#[test]
fn a_failed_requirement_blocks_but_an_ordering_edge_does_not() {
    let steps = [
        Step { name: "a", ..STEP },
        Step {
            name: "needs a",
            needs: &["a"],
            ..STEP
        },
        Step {
            name: "needs needs a",
            needs: &["needs a"],
            ..STEP
        },
        Step {
            name: "after a",
            after: &["a"],
            ..STEP
        },
    ];
    let steps: Vec<&Step> = steps.iter().collect();
    let outcomes = run(&steps, 4, &passing_unless("a"), |_| Ok(())).unwrap();
    let statuses: Vec<Status> = outcomes.iter().map(|o| o.status).collect();
    assert_eq!(
        statuses,
        [
            Status::Failed,
            Status::Blocked,
            Status::Blocked,
            Status::Passed
        ]
    );
}

#[test]
fn a_dependency_outside_the_selection_is_ignored() {
    let steps = [Step {
        name: "a",
        needs: &["not selected"],
        ..STEP
    }];
    let steps: Vec<&Step> = steps.iter().collect();
    let outcomes = run(&steps, 1, &passing_unless(""), |_| Ok(())).unwrap();
    assert_eq!(outcomes[0].status, Status::Passed);
}

#[test]
fn a_dependency_cycle_is_reported_as_blocked() {
    let steps = [
        Step {
            name: "a",
            needs: &["b"],
            ..STEP
        },
        Step {
            name: "b",
            needs: &["a"],
            ..STEP
        },
    ];
    let steps: Vec<&Step> = steps.iter().collect();
    let outcomes = run(&steps, 2, &passing_unless(""), |_| Ok(())).unwrap();
    assert!(outcomes.iter().all(|o| o.status == Status::Blocked));
}

#[test]
fn concurrency_is_bounded_and_a_lane_runs_one_step_at_a_time() {
    let lane = Some(Lane::Root);
    let steps = [
        Step {
            name: "a",
            lane,
            ..STEP
        },
        Step {
            name: "b",
            lane,
            ..STEP
        },
        Step { name: "c", ..STEP },
        Step { name: "d", ..STEP },
        Step { name: "e", ..STEP },
    ];
    let steps: Vec<&Step> = steps.iter().collect();
    let running = Mutex::new(Vec::<&str>::new());
    let most = AtomicUsize::new(0);
    let lane_clash = AtomicUsize::new(0);
    let execute = |step: &Step| {
        {
            let mut running = running.lock().unwrap();
            if step.lane.is_some() && running.iter().any(|name| ["a", "b"].contains(name)) {
                lane_clash.fetch_add(1, Ordering::SeqCst);
            }
            running.push(step.name);
            most.fetch_max(running.len(), Ordering::SeqCst);
        }
        thread::sleep(Duration::from_millis(30));
        running.lock().unwrap().retain(|name| *name != step.name);
        Outcome::without_run(step.name, Status::Passed, "")
    };
    run(&steps, 2, &execute, |_| Ok(())).unwrap();
    assert_eq!(most.load(Ordering::SeqCst), 2);
    assert_eq!(lane_clash.load(Ordering::SeqCst), 0);
}
