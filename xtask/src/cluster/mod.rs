mod apps;
mod check;
mod compose;
mod far;
mod listen;
mod load;
mod measure;
mod people;
mod place;
mod relay;
mod tally;

use crate::error::{Error, Result};
use compose::{Compose, server};
use load::{Crowd, Plan, Work};
use people::Person;
use place::{Door, MOST_SERVERS, origin};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const APPS: &[&str] = &["contacts", "chat", "mail", "wiki"];
const PEOPLE_FOR_CHECKS: usize = 30;
const SERVER_IMAGE: &str = "ghcr.io/a-cloud-dev/a.cloud";
const DATABASE_IMAGE: &str = "ghcr.io/a-cloud-dev/a.cloud-db";
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Options {
    pub servers: Option<String>,
    pub version: Option<String>,
    pub next: Option<String>,
    pub people: Option<String>,
    pub seconds: Option<String>,
    pub work: Option<String>,
}

fn number(given: Option<&str>, otherwise: usize) -> Result<usize> {
    given.map_or(Ok(otherwise), |text| {
        text.parse()
            .ok()
            .filter(|number| *number > 0)
            .ok_or_else(|| Error::new(format!("`{text}` is not a number above zero")))
    })
}

pub fn run(root: &Path, words: &[String], options: &Options, out: &mut impl Write) -> Result<bool> {
    let compose = Compose::open(root)?;
    let what = words.get(1).map(String::as_str);
    let measured = measure::Options {
        people: number(options.people.as_deref(), 400)?,
        seconds: number(options.seconds.as_deref(), 60)? as u64,
    };
    match words.first().map(String::as_str) {
        Some("up") => up(compose.with_keys()?, options, out),
        Some("down") => down(&compose, out),
        Some("load") => load(&compose, options, &measured, out),
        Some("measure") => {
            people::invite(&compose, measured.people)?;
            measure::run(&compose, what, &measured, out)
        }
        Some("check") => {
            let only = what.filter(|name| *name != "all");
            check::run(&check::Ground::new(compose)?, only, out)
        }
        _ => Err(Error::new(
            "say what: up, load, measure <growth|limits|quiet|cost|edge>, check <name|all|update> or down",
        )),
    }
}

fn up(mut compose: Compose, options: &Options, out: &mut impl Write) -> Result<bool> {
    let servers = number(options.servers.as_deref(), 2)?;
    if servers > MOST_SERVERS {
        return Err(Error::new(format!("{MOST_SERVERS} servers at most")));
    }
    let version = options.version.as_deref().unwrap_or(VERSION);
    let next = options.next.as_deref().unwrap_or(version);
    for one in 1..=MOST_SERVERS {
        compose.set(
            &format!("SERVER_{one}_IMAGE"),
            &format!("{SERVER_IMAGE}:{version}"),
        )?;
        compose.set(&format!("SERVER_{one}_DB"), "db:5432")?;
    }
    compose.set("CLUSTER_DB_IMAGE", &format!("{DATABASE_IMAGE}:{next}"))?;
    compose.set("NEW_IMAGE", &format!("{SERVER_IMAGE}:{next}"))?;
    compose.set("CLUSTER_ROUTES", "shared")?;
    let missing = compose.missing_images()?;
    if !missing.is_empty() {
        writeln!(
            out,
            "NO   these images are not here, and nothing is downloaded: {}",
            missing.join(", ")
        )?;
        return Ok(false);
    }
    compose.run(&["up", "-d", "--wait", "db", "garage"])?;
    let wanted: Vec<usize> = (1..=servers).collect();
    compose.only_servers(&wanted)?;
    compose.run(&["up", "-d", "--no-deps", "proxy"])?;
    furnish(&compose, out)?;
    writeln!(
        out,
        "yes  {} at {}, {}",
        version,
        origin(),
        wanted
            .iter()
            .map(|one| server(*one))
            .collect::<Vec<_>>()
            .join(", ")
    )?;
    Ok(true)
}

fn furnish(compose: &Compose, out: &mut impl Write) -> Result<()> {
    let is_served = || Ok(place::client(Door::Front, 0).page("/up")?.status == 200);
    check::eventually(Duration::from_secs(30), is_served)?
        .ok_or_else(|| Error::new("the front door does not answer"))?;
    people::set_up_first(compose)?;
    let made = people::invite(compose, PEOPLE_FOR_CHECKS)?;
    writeln!(out, "{made} made-up people are new")?;
    apps::install_all(&mut Person::sign_in(compose, 0, Door::Front)?, APPS)?;
    writeln!(out, "installed: {}", APPS.join(", "))?;
    Ok(())
}

fn down(compose: &Compose, out: &mut impl Write) -> Result<bool> {
    compose.run(&["down", "--volumes"])?;
    writeln!(out, "yes  the cluster and its made-up data are gone")?;
    Ok(true)
}

fn load(
    compose: &Compose,
    options: &Options,
    measured: &measure::Options,
    out: &mut impl Write,
) -> Result<bool> {
    let work = Work::named(options.work.as_deref())?;
    people::invite(compose, measured.people)?;
    let crowd = Crowd::gather(compose, measured.people)?;
    let tally = crowd.work(Plan {
        people: measured.people,
        seconds: measured.seconds,
        pause: Duration::from_millis(500),
        work,
        door: Door::Front,
    });
    tally.write(measured.seconds as f64, out)?;
    Ok(tally.faults() == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_or_refused() {
        assert_eq!(number(None, 7).unwrap(), 7);
        assert_eq!(number(Some("12"), 7).unwrap(), 12);
        assert!(number(Some("0"), 7).is_err());
        assert!(number(Some("many"), 7).is_err());
    }
}
