use crate::ci::env::Env;
use crate::ci::plan::{Split, Step};
use crate::error::{Error, Result};
use std::collections::BTreeSet;
use std::fs::File;
use std::process::Stdio;

const LISTED: &str = ": test";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shard {
    number: usize,
    count: usize,
}

impl Shard {
    pub fn parse(text: &str) -> Result<Self> {
        text.split_once('/')
            .and_then(|(number, count)| Some((number.parse().ok()?, count.parse().ok()?)))
            .filter(|(number, count)| (1..=*count).contains(number))
            .map(|(number, count)| Self { number, count })
            .ok_or_else(|| Error::new(format!("--shard needs a part such as 2/4, got `{text}`")))
    }

    fn share(self, listing: &str) -> Vec<String> {
        let names: BTreeSet<&str> = listing
            .lines()
            .filter_map(|line| line.strip_suffix(LISTED))
            .collect();
        names
            .into_iter()
            .skip(self.number - 1)
            .step_by(self.count)
            .map(str::to_owned)
            .collect()
    }

    fn names(self, env: &Env, step: &Step, log: &File) -> Result<Vec<String>> {
        let output = env
            .command(step.program)
            .args(step.args)
            .args(["--", "--list", "--format", "terse"])
            .stdin(Stdio::null())
            .stderr(log.try_clone()?)
            .output()?;
        if !output.status.success() {
            return Err(Error::new("the tests cannot be listed"));
        }
        let share = self.share(&String::from_utf8_lossy(&output.stdout));
        if share.is_empty() {
            return Err(Error::new("this part holds no test"));
        }
        Ok(share)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Extra {
    pub options: Vec<String>,
    pub filters: Vec<String>,
}

pub fn extra(env: &Env, step: &Step, shard: Option<Shard>, log: &File) -> Result<Extra> {
    let (Some(split), Some(shard)) = (step.split, shard) else {
        return Ok(Extra::default());
    };
    Ok(match split {
        Split::Tests => Extra {
            options: Vec::new(),
            filters: std::iter::once("--exact".to_owned())
                .chain(shard.names(env, step, log)?)
                .collect(),
        },
        Split::Browser => Extra {
            options: vec![format!("--shard={}/{}", shard.number, shard.count)],
            filters: Vec::new(),
        },
    })
}

pub fn only(
    steps: Vec<&'static Step>,
    names: Option<&str>,
    shard: Option<Shard>,
) -> Result<Vec<&'static Step>> {
    let chosen = match names {
        None => steps,
        Some(names) => names
            .split(',')
            .map(|name| {
                let name = name.trim();
                steps
                    .iter()
                    .find(|step| step.name == name)
                    .copied()
                    .ok_or_else(|| unknown(name, &steps))
            })
            .collect::<Result<_>>()?,
    };
    match chosen.iter().find(|step| step.split.is_none()) {
        Some(step) if shard.is_some() => Err(Error::new(format!(
            "--shard: `{}` cannot be divided",
            step.name
        ))),
        _ => Ok(chosen),
    }
}

fn unknown(name: &str, steps: &[&Step]) -> Error {
    let known: Vec<&str> = steps.iter().map(|step| step.name).collect();
    Error::new(format!(
        "--only: no step `{name}`, there are: {}",
        known.join(", ")
    ))
}

#[cfg(test)]
#[path = "part_tests.rs"]
mod tests;
