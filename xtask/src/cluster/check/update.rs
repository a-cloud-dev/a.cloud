use super::{Ground, kept, once, rights, together};
use crate::cluster::apps::{heard, say, talk_with};
use crate::cluster::place::Door;
use crate::error::{Error, Result};
use crate::smoke::{expect, pattern, unique};
use std::io::Write;

const TEXT: &str = "written before the update";

struct Steps<'a, W> {
    out: &'a mut W,
    broken: usize,
}

impl<W: Write> Steps<'_, W> {
    fn say(&mut self, promise: &str, outcome: Result<String>) -> Result<()> {
        match outcome {
            Ok(found) => writeln!(self.out, "yes  {promise} ({found})")?,
            Err(error) => {
                self.broken += 1;
                writeln!(self.out, "NO   {promise}: {error}")?;
            }
        }
        self.out.flush().map_err(Error::from)
    }
}

pub fn run(ground: &Ground, out: &mut impl Write) -> Result<bool> {
    let old = ground.compose.setting("SERVER_1_IMAGE")?.to_owned();
    let new = ground.compose.setting("NEW_IMAGE")?.to_owned();
    expect(old != new && ground.servers.len() >= 3, || {
        "this needs three servers of the old version and an empty database: cargo xtask cluster down, then up --servers 3 --version 0.8.3 --next 0.8.4".to_owned()
    })?;
    let mut steps = Steps { out, broken: 0 };
    let mut host = ground.person(1)?;
    let guest = ground.person(2)?;
    let folder = host.own_folder()?;
    let bytes = pattern(100_000);
    let file = host.put_file(Door::Front, folder, "before.bin", bytes.clone())?;
    let room = talk_with(&host, &[&guest], &unique())?;
    say(&host, Door::Front, &room, TEXT, &unique())?;

    let mut mixed = ground.clone();
    let last = ground.servers[ground.servers.len() - 1];
    mixed.compose.set(&format!("SERVER_{last}_IMAGE"), &new)?;
    let started = mixed.compose.start(last);
    let can_go_on = started.is_ok();
    steps.say(
        "the first new server starts beside the old ones",
        started.map(|took| format!("up after {took:.0?}")),
    )?;
    if can_go_on {
        side_by_side(&mixed, &mut steps)?;
    }

    let first = ground.servers[0];
    mixed.compose.kill(first)?;
    steps.say(
        "an old server that falls over comes back",
        mixed
            .compose
            .start(first)
            .map(|took| format!("up after {took:.0?}")),
    )?;

    for number in &ground.servers {
        mixed.compose.set(&format!("SERVER_{number}_IMAGE"), &new)?;
        mixed.compose.start(*number)?;
    }
    let mut reader = host.at(mixed.door(0));
    let read = reader.send("GET", &format!("/files/{file}/content"), &[], Vec::new())?;
    steps.say(
        "all is there once every server is new",
        expect(
            read.status == 200
                && read.body == bytes
                && heard(&guest, mixed.door(1), &room)?.contains(&TEXT.to_owned()),
            || "the file or the message from before is gone".to_owned(),
        )
        .map(|()| "a file and a message from before".to_owned()),
    )?;
    conclude(steps)
}

fn conclude(steps: Steps<'_, impl Write>) -> Result<bool> {
    let broken = steps.broken;
    let sentence = if broken == 0 {
        "yes: two versions may run side by side".to_owned()
    } else {
        format!("NO: {broken} things break; until they are mended all servers stop for an update")
    };
    writeln!(steps.out, "{sentence}")?;
    Ok(broken == 0)
}

fn side_by_side(mixed: &Ground, steps: &mut Steps<'_, impl Write>) -> Result<()> {
    steps.say(
        "old and new have the files each other's pages name",
        together::page_files(mixed),
    )?;
    steps.say(
        "a message goes from old to new pages",
        together::news(mixed),
    )?;
    steps.say(
        "two people in one page, one old, one new",
        together::rooms(&mixed.turned()),
    )?;
    steps.say("jobs are done once by both", once::jobs(mixed))?;
    steps.say(
        "a share taken back on an old server is gone on the new",
        rights::share(mixed),
    )?;
    steps.say(
        "a share taken back on the new server is gone on the old",
        rights::share(&mixed.turned()),
    )?;
    steps.say("one session counts for both", rights::sessions(mixed))?;
    steps.say(
        "an upload begun on the new server ends on an old one",
        kept::upload(mixed),
    )
}
