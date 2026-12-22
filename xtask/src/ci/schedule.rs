use crate::ci::plan::Step;
use crate::error::Result;
use std::sync::mpsc;
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Passed,
    Failed,
    Blocked,
    NotCovered,
}

impl Status {
    pub fn is_failure(self) -> bool {
        matches!(self, Self::Failed | Self::Blocked)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Passed => "ok",
            Self::Failed => "FAIL",
            Self::Blocked => "BLOCKED",
            Self::NotCovered => "NOT COVERED",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub name: String,
    pub status: Status,
    pub seconds: f32,
    pub log: Option<String>,
    pub detail: Option<String>,
}

impl Outcome {
    pub fn without_run(name: &str, status: Status, detail: impl Into<String>) -> Self {
        Self {
            name: name.to_owned(),
            status,
            seconds: 0.0,
            log: None,
            detail: Some(detail.into()),
        }
    }
}

pub enum Event<'a> {
    Started(&'a Step),
    Finished(&'a Outcome),
}

enum Next {
    Wait,
    Start,
    Settle(Outcome),
}

fn next(step: &Step, steps: &[&Step], done: &[Option<Outcome>], busy: &[&Step]) -> Next {
    let lookup = |name: &str| {
        steps
            .iter()
            .position(|other| other.name == name)
            .map(|index| done[index].as_ref())
    };
    let waiting = step
        .needs
        .iter()
        .chain(step.after)
        .any(|name| matches!(lookup(name), Some(None)));
    if waiting {
        return Next::Wait;
    }
    for name in step.needs {
        let Some(Some(dependency)) = lookup(name) else {
            continue;
        };
        if dependency.status != Status::Passed {
            let status = if dependency.status.is_failure() {
                Status::Blocked
            } else {
                Status::NotCovered
            };
            return Next::Settle(Outcome::without_run(
                step.name,
                status,
                format!("needs `{name}`"),
            ));
        }
    }
    let lane_taken = step.lane.is_some() && busy.iter().any(|other| other.lane == step.lane);
    if lane_taken { Next::Wait } else { Next::Start }
}

pub fn run(
    steps: &[&Step],
    jobs: usize,
    execute: &(dyn Fn(&Step) -> Outcome + Sync),
    mut observe: impl FnMut(Event<'_>) -> Result<()>,
) -> Result<Vec<Outcome>> {
    let mut done: Vec<Option<Outcome>> = steps.iter().map(|_| None).collect();
    let mut started = vec![false; steps.len()];
    let (sender, receiver) = mpsc::channel::<(usize, Outcome)>();
    thread::scope(|scope| {
        let mut busy: Vec<&Step> = Vec::new();
        loop {
            let mut progressed = false;
            for (index, step) in steps.iter().copied().enumerate() {
                if started[index] || done[index].is_some() {
                    continue;
                }
                match next(step, steps, &done, &busy) {
                    Next::Wait => {}
                    Next::Settle(outcome) => {
                        observe(Event::Finished(&outcome))?;
                        done[index] = Some(outcome);
                        progressed = true;
                    }
                    Next::Start if busy.len() < jobs.max(1) => {
                        observe(Event::Started(step))?;
                        started[index] = true;
                        busy.push(step);
                        let sender = sender.clone();
                        scope.spawn(move || sender.send((index, execute(step))));
                    }
                    Next::Start => {}
                }
            }
            if progressed {
                continue;
            }
            if busy.is_empty() {
                break;
            }
            let Ok((index, outcome)) = receiver.recv() else {
                break;
            };
            busy.retain(|step| step.name != steps[index].name);
            observe(Event::Finished(&outcome))?;
            done[index] = Some(outcome);
        }
        Ok::<(), crate::error::Error>(())
    })?;
    Ok(steps
        .iter()
        .zip(done)
        .map(|(step, outcome)| {
            outcome.unwrap_or_else(|| {
                Outcome::without_run(step.name, Status::Blocked, "never became ready")
            })
        })
        .collect())
}

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;
