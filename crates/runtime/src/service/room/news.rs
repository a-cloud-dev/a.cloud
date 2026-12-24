use super::{Queued, Room, State};
use crate::service::{
    event::{Event, News},
    limits::ServiceLimits,
};

const MAX_NAME_BYTES: usize = 200;

impl Room {
    pub(crate) fn listen(&self, line: u64, name: String) -> bool {
        let mut state = self.state();
        let most = self.limits.max_names_per_connection;
        let Some(found) = state.lines.get_mut(&line) else {
            return false;
        };
        let is_new = !found.names.contains(&name);
        if name.len() > MAX_NAME_BYTES || (is_new && found.names.len() >= most) {
            return false;
        }
        found.names.insert(name.clone());
        state.listeners.entry(name).or_default().insert(line);
        true
    }

    pub(crate) fn tell(&self, name: &str, text: &str) {
        let mut state = self.state();
        let lines: Vec<u64> = state
            .listeners
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for line in lines {
            state.tell(line, name, text, &self.limits);
        }
        drop(state);
        self.wake.notify_one();
    }

    pub(crate) fn missed(&self) {
        let mut state = self.state();
        let listening: Vec<u64> = state
            .lines
            .iter()
            .filter(|(_, line)| !line.names.is_empty())
            .map(|(id, _)| *id)
            .collect();
        for line in listening {
            state.miss(line);
        }
        drop(state);
        self.wake.notify_one();
    }
}

impl State {
    pub(crate) fn stop_listening(&mut self, name: &str, line: u64) {
        if let Some(found) = self.listeners.get_mut(name) {
            found.remove(&line);
            if found.is_empty() {
                self.listeners.remove(name);
            }
        }
    }

    fn tell(&mut self, line: u64, name: &str, text: &str, limits: &ServiceLimits) {
        let Some(found) = self.lines.get_mut(&line) else {
            return;
        };
        let is_long = self.events.len() >= limits.max_events_waiting / 2;
        if is_long || found.news >= limits.max_news_waiting {
            self.miss(line);
            return;
        }
        found.news += 1;
        self.events.push_back(Queued {
            event: Event::Told(News {
                connection: line,
                name: name.to_owned(),
                text: text.to_owned(),
            }),
            _permit: None,
        });
    }

    fn miss(&mut self, line: u64) {
        let Some(found) = self.lines.get_mut(&line) else {
            return;
        };
        if !std::mem::replace(&mut found.has_missed, true) {
            self.events.push_back(Queued {
                event: Event::Missed(line),
                _permit: None,
            });
        }
    }
}
