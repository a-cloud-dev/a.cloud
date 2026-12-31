use super::people::Person;
use super::place::Door;
use crate::error::{Error, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub event: String,
    pub data: String,
}

pub struct Listener {
    told: Receiver<Told>,
}

impl Listener {
    pub fn to_app(person: &Person, door: Door, props: &Value) -> Result<Self> {
        let path = props["watching"]["url"]
            .as_str()
            .ok_or_else(|| Error::new("the page has no address for news"))?;
        Self::to(person, door, path)
    }

    pub fn to(person: &Person, door: Door, path: &str) -> Result<Self> {
        let body = person.at(door).stream(path)?;
        let (sender, told) = channel();
        thread::spawn(move || {
            read_events(body, |one| sender.send(one).is_ok());
        });
        Ok(Self { told })
    }

    pub fn wait_for(
        &self,
        longest: Duration,
        is_it: impl Fn(&Told) -> bool,
    ) -> Option<(Told, Duration)> {
        let begun = Instant::now();
        while let Some(left) = longest.checked_sub(begun.elapsed()) {
            let one = self.told.recv_timeout(left).ok()?;
            if is_it(&one) {
                return Some((one, begun.elapsed()));
            }
        }
        None
    }
}

fn read_events(body: impl Read, mut keep: impl FnMut(Told) -> bool) {
    let mut event = "message".to_owned();
    let mut data = String::new();
    for line in BufReader::new(body).lines() {
        let Ok(line) = line else { return };
        if let Some(name) = line.strip_prefix("event:") {
            name.trim().clone_into(&mut event);
        } else if let Some(more) = line.strip_prefix("data:") {
            data.push_str(more.trim_start());
        } else if line.is_empty() && !data.is_empty() {
            let told = Told {
                event: std::mem::replace(&mut event, "message".to_owned()),
                data: std::mem::take(&mut data),
            };
            if !keep(told) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_read_from_a_stream() {
        let text = "id: 1\nevent: hello\ndata: abc\n\n: still here\n\ndata: {\"only\":[]}\n\n";
        let mut found = Vec::new();

        read_events(text.as_bytes(), |one| {
            found.push((one.event, one.data));
            true
        });

        assert_eq!(found[0], ("hello".to_owned(), "abc".to_owned()));
        assert_eq!(found[1], ("message".to_owned(), "{\"only\":[]}".to_owned()));
    }
}
