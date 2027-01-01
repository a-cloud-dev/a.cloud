use std::sync::Arc;

use super::{Queued, Room, State};
use crate::service::{
    Guest,
    event::{Event, Outcome},
    limits::ServiceLimits,
};

const MAX_NAME_BYTES: usize = 200;
const FAILED: &str = "this step failed";
const NOBODY: &str = "nobody is signed in on this connection";

impl Room {
    pub(crate) fn step(self: &Arc<Self>, name: String, input: Vec<u8>, by: Option<u64>) -> u64 {
        let bytes = input.len();
        let is_large = name.len() > MAX_NAME_BYTES || bytes > self.limits.max_step_bytes;
        let (step, begun) = self.state().begin_step(bytes, by, is_large, &self.limits);
        let by = match begun {
            Ok(by) => by,
            Err(refusal) => {
                if refusal == NOBODY {
                    self.tell_of_visitor(&name, by);
                }
                let answer = Err(refusal.to_owned());
                self.push(Event::Answered(Outcome { step, answer }));
                return step;
            }
        };
        let room = self.clone();
        tokio::spawn(async move {
            let turn = room.running_steps.clone().acquire_owned().await.ok();
            let place = room.shared.steps.clone().acquire_owned().await.ok();
            let answer = if room.state().may_run(by.as_ref()) {
                let host = room.host.clone();
                let ran = tokio::spawn(async move { host.step(&name, input, by.as_ref()).await });
                ran.await.unwrap_or_else(|_| Err(FAILED.to_owned()))
            } else {
                Err(NOBODY.to_owned())
            };
            drop(place);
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

    fn tell_of_visitor(&self, step: &str, by: Option<u64>) {
        let guest = by.and_then(|line| self.state().guest(line));
        if let Some(guest) = guest.filter(|guest| guest.target.is_none()) {
            self.host.turned_away(step, &guest);
        }
    }
}

impl State {
    fn may_run(&self, by: Option<&Guest>) -> bool {
        by.is_none_or(|guest| !self.is_closed && self.signed_in(guest.connection).is_some())
    }

    fn begin_step(
        &mut self,
        bytes: usize,
        by: Option<u64>,
        is_large: bool,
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
            _ if self.refuses_steps => Err("this part is ending"),
            _ if is_large => Err("this step is too large"),
            _ if is_full => Err("too many steps are waiting"),
            by => by.inspect(|_| self.held_bytes = held),
        };
        (self.last, begun)
    }
}
