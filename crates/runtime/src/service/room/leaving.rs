use super::Room;
use crate::service::event::Event;

impl Room {
    pub(in crate::service) fn begin_leaving(&self, takes_steps: bool) -> Vec<u64> {
        let mut state = self.state();
        state.is_leaving = true;
        state.refuses_steps = !takes_steps;
        let visitors = state.lines.iter().filter(|(_, line)| line.target.is_none());
        let mut lines: Vec<u64> = visitors.map(|(id, _)| *id).collect();
        lines.sort_unstable();
        lines
    }

    pub(in crate::service) fn ask_to_leave(&self, line: u64) {
        if self.state().lines.contains_key(&line) {
            self.push(Event::Stopping(line));
        }
    }

    pub(in crate::service) fn is_empty(&self) -> bool {
        self.state().lines.is_empty()
    }

    pub(in crate::service) fn cut(&self, line: u64) {
        if let Some(found) = self.state().lines.get(&line) {
            found.cut.cancel();
        }
    }

    pub(in crate::service) fn end(&self) {
        let mut state = self.state();
        state.is_closed = true;
        state.events.clear();
        for line in state.lines.values() {
            line.cut.cancel();
        }
    }
}
