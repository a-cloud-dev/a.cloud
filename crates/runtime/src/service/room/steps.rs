use std::sync::Arc;

use super::{Queued, Room, State};
use crate::service::{
    Guest,
    event::{Event, Outcome},
    limits::ServiceLimits,
};

const FAILED: &str = "this step failed";
const NOBODY: &str = "nobody is signed in on this connection";

impl Room {
    pub(crate) fn step(self: &Arc<Self>, name: String, input: Vec<u8>, by: Option<u64>) -> u64 {
        let bytes = input.len();
        let (step, begun) = self.state().begin_step(bytes, by, &self.limits);
        let by = match begun {
            Ok(by) => by,
            Err(refusal) => {
                let answer = Err(refusal.to_owned());
                self.push(Event::Answered(Outcome { step, answer }));
                return step;
            }
        };
        let room = self.clone();
        tokio::spawn(async move {
            let turn = room.running_steps.clone().acquire_owned().await.ok();
            let host = room.host.clone();
            let ran = tokio::spawn(async move { host.step(&name, input, by.as_ref()).await });
            let answer = ran.await.unwrap_or_else(|_| Err(FAILED.to_owned()));
            let mut state = room.state();
            state.held_bytes = state.held_bytes.saturating_sub(bytes);
            state.events.push_back(Queued {
                event: Event::Answered(Outcome { step, answer }),
                _permit: turn,
            });
            drop(state);
            room.wake.notify_one();
        });
        step
    }
}

impl State {
    fn begin_step(
        &mut self,
        bytes: usize,
        by: Option<u64>,
        limits: &ServiceLimits,
    ) -> (u64, Result<Option<Guest>, &'static str>) {
        self.last += 1;
        self.steps += 1;
        let held = self.held_bytes.saturating_add(bytes);
        let is_full = self.steps > limits.max_steps_waiting || held > limits.max_part_held_bytes;
        let by = by
            .map(|line| self.signed_in(line).ok_or(NOBODY))
            .transpose();
        let begun = match by {
            _ if self.is_draining => Err("this part is ending"),
            _ if is_full => Err("too many steps are waiting"),
            by => by.inspect(|_| self.held_bytes = held),
        };
        (self.last, begun)
    }
}
