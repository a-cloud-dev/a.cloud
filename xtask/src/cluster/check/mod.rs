mod alive;
mod kept;
mod once;
mod rights;
mod together;
mod update;

use super::compose::{Compose, wait_until_up};
use super::people::Person;
use super::place::Door;
use crate::error::{Error, Result};
use std::io::Write;
use std::time::{Duration, Instant};

pub const AT_ONCE: Duration = Duration::from_secs(4);

#[derive(Clone)]
pub struct Ground {
    pub compose: Compose,
    pub servers: Vec<usize>,
}

type Check = fn(&Ground) -> Result<String>;

const CHECKS: &[(&str, &str, Check)] = &[
    ("jobs", "every job is done exactly once", once::jobs),
    (
        "jobs-dead-server",
        "and also when a server dies in the middle",
        once::jobs_when_a_server_dies,
    ),
    (
        "changes",
        "no confirmed change is lost when a server dies",
        kept::changes,
    ),
    (
        "upload",
        "an upload begun on one server ends on another",
        kept::upload,
    ),
    (
        "sharing",
        "a share taken back is gone on every server within 4 s",
        rights::share,
    ),
    (
        "suspension",
        "a suspended person is out on every server within 4 s",
        rights::suspension,
    ),
    (
        "cut",
        "a server cut off from the database refuses within 4 s",
        rights::cut,
    ),
    (
        "sessions",
        "one sign-in counts everywhere, signing out too",
        rights::sessions,
    ),
    (
        "password-rule",
        "a stricter password rule counts on every server",
        rights::password_rule,
    ),
    (
        "news",
        "a message arrives in open pages of every server within 4 s",
        together::news,
    ),
    (
        "rooms",
        "two people in one page see each other across servers",
        together::rooms,
    ),
    (
        "page-files",
        "each server has the files the pages of the others name",
        together::page_files,
    ),
    (
        "search",
        "what one server stores, every server finds",
        together::search,
    ),
    (
        "join",
        "a joining server costs nobody a request",
        alive::join,
    ),
    (
        "leave",
        "a server that is stopped costs nobody a request",
        alive::leave,
    ),
];

pub fn run(ground: &Ground, only: Option<&str>, out: &mut impl Write) -> Result<bool> {
    if only == Some("update") {
        return update::run(ground, out);
    }
    let chosen: Vec<_> = CHECKS
        .iter()
        .filter(|(name, ..)| only.is_none_or(|wanted| wanted == *name))
        .collect();
    if chosen.is_empty() {
        let names: Vec<&str> = CHECKS.iter().map(|(name, ..)| *name).collect();
        return Err(Error::new(format!(
            "no such check; there are {}, update",
            names.join(", ")
        )));
    }
    let mut are_all_well = true;
    for (name, promise, check) in chosen {
        for number in &ground.servers {
            ground.compose.start(*number)?;
        }
        let begun = Instant::now();
        let outcome = check(ground);
        let seconds = begun.elapsed().as_secs();
        match outcome {
            Ok(found) => writeln!(out, "yes  {name:<17} {promise} ({found}, {seconds} s)")?,
            Err(error) => {
                are_all_well = false;
                writeln!(out, "NO   {name:<17} {promise}: {error} ({seconds} s)")?;
            }
        }
        out.flush()?;
    }
    writeln!(out, "{}", if are_all_well { "yes" } else { "NO" })?;
    Ok(are_all_well)
}

impl Ground {
    pub fn new(compose: Compose) -> Result<Self> {
        let servers = compose.running()?;
        if servers.len() < 2 {
            return Err(Error::new(
                "two servers at least are needed: cargo xtask cluster up --servers 4",
            ));
        }
        for number in &servers {
            wait_until_up(*number)?;
        }
        Ok(Self { compose, servers })
    }

    pub fn turned(&self) -> Self {
        let mut servers = self.servers.clone();
        servers.reverse();
        Self {
            compose: self.compose.clone(),
            servers,
        }
    }

    pub fn door(&self, turn: usize) -> Door {
        Door::Server(self.servers[turn % self.servers.len()])
    }

    pub fn person(&self, number: usize) -> Result<Person> {
        Person::sign_in(&self.compose, number, Door::Front)
    }
}

pub fn eventually(
    longest: Duration,
    mut is_so: impl FnMut() -> Result<bool>,
) -> Result<Option<Duration>> {
    let begun = Instant::now();
    loop {
        let asked = begun.elapsed();
        if is_so()? {
            return Ok(Some(asked));
        }
        if asked > longest {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_check_has_a_name_of_its_own() {
        let names: BTreeSet<&str> = CHECKS.iter().map(|(name, ..)| *name).collect();

        assert_eq!(names.len(), CHECKS.len());
    }

    #[test]
    fn waiting_ends_with_the_time_it_took_or_with_nothing() {
        let mut asked = 0;
        let found = eventually(Duration::from_secs(5), || {
            asked += 1;
            Ok(asked == 3)
        });

        assert!(found.unwrap().is_some());
        assert!(eventually(Duration::ZERO, || Ok(false)).unwrap().is_none());
    }
}
