use super::Ground;
use crate::cluster::apps::view;
use crate::cluster::load::kind_of;
use crate::cluster::people::Person;
use crate::cluster::place::{Door, MOST_SERVERS};
use crate::error::{Error, Result};
use crate::smoke::expect;
use crate::smoke::steps::status_error;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

const VISITORS: usize = 6;
const FIRST_VISITOR: usize = 20;
const AFTERWARDS: Duration = Duration::from_secs(20);
const PAUSE: Duration = Duration::from_millis(50);
const READY: Duration = Duration::from_secs(120);

struct Watched {
    answered: usize,
    faults: BTreeMap<String, usize>,
}

pub fn join(ground: &Ground) -> Result<String> {
    let newcomer = (1..=MOST_SERVERS)
        .find(|number| !ground.servers.contains(number))
        .ok_or_else(|| Error::new("all servers run already; start with four at most"))?;
    let person = ground.person(FIRST_VISITOR)?;
    let mut has_apps = None;
    let watched = while_visiting(ground, || {
        ground.compose.start(newcomer)?;
        has_apps = apps_after(&person, Door::Server(newcomer));
        Ok(())
    });
    ground.compose.stop(newcomer)?;
    let watched = watched?;
    watched.verdict()?;
    let late =
        has_apps.ok_or_else(|| Error::new("the newcomer is up but never showed the apps"))?;
    expect(late < PAUSE * 20, || {
        format!("the newcomer said it was up {late:.1?} before it had the apps")
    })?;
    Ok(format!("{} requests, no fault", watched.answered))
}

pub fn leave(ground: &Ground) -> Result<String> {
    let going = ground.servers[ground.servers.len() - 1];
    let watched = while_visiting(ground, || ground.compose.stop(going));
    ground.compose.start(going)?;
    let watched = watched?;
    watched.verdict()?;
    Ok(format!("{} requests, no fault", watched.answered))
}

fn apps_after(person: &Person, door: Door) -> Option<Duration> {
    let begun = Instant::now();
    while begun.elapsed() < READY {
        let asked = begun.elapsed();
        if view(person, door, "/apps/mail").is_ok() {
            return Some(asked);
        }
        sleep(PAUSE);
    }
    None
}

fn while_visiting(ground: &Ground, change: impl FnOnce() -> Result<()>) -> Result<Watched> {
    let visitors = (FIRST_VISITOR..FIRST_VISITOR + VISITORS)
        .map(|number| ground.person(number))
        .collect::<Result<Vec<Person>>>()?;
    let is_over = AtomicBool::new(false);
    thread::scope(|scope| {
        let visiting: Vec<_> = visitors
            .iter()
            .map(|person| scope.spawn(|| visit(person, &is_over)))
            .collect();
        let changed = change();
        sleep(AFTERWARDS);
        is_over.store(true, Ordering::Relaxed);
        let mut all = Watched {
            answered: 0,
            faults: BTreeMap::new(),
        };
        for one in visiting {
            let one = one
                .join()
                .map_err(|_| Error::new("a visitor ended early"))?;
            all.answered += one.answered;
            for (why, count) in one.faults {
                *all.faults.entry(why).or_default() += count;
            }
        }
        changed.map(|()| all)
    })
}

fn visit(person: &Person, is_over: &AtomicBool) -> Watched {
    let mut watched = Watched {
        answered: 0,
        faults: BTreeMap::new(),
    };
    while !is_over.load(Ordering::Relaxed) {
        for path in ["/files", "/apps/mail"] {
            match opened(person, path) {
                Ok(()) => watched.answered += 1,
                Err(error) => {
                    *watched
                        .faults
                        .entry(kind_of(&error.to_string()))
                        .or_default() += 1;
                }
            }
        }
        sleep(PAUSE);
    }
    watched
}

fn opened(person: &Person, path: &str) -> Result<()> {
    if path.starts_with("/apps/") {
        return view(person, Door::Front, path).map(drop);
    }
    let reply = person.at(Door::Front).page(path)?;
    expect(reply.status == 200, || {
        status_error(&format!("GET {path}"), &reply)
    })
}

impl Watched {
    fn verdict(&self) -> Result<()> {
        let faults: usize = self.faults.values().sum();
        let first = self.faults.keys().next().cloned().unwrap_or_default();
        expect(faults == 0, || {
            format!(
                "{faults} of {} requests failed, for example: {first}",
                faults + self.answered
            )
        })
    }
}
