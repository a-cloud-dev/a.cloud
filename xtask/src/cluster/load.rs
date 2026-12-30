use super::apps::{mail_address, say, send_mail, talk_with, view};
use super::compose::Compose;
use super::people::Person;
use super::place::Door;
use super::tally::Tally;
use crate::error::{Error, Result};
use crate::smoke::http::Client;
use crate::smoke::steps::status_error;
use crate::smoke::{expect, pattern, unique};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

const PEOPLE_IN_A_TALK: usize = 10;
const SIGNING_IN_AT_ONCE: usize = 8;
const FILE_BYTES: usize = 200 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Everything,
    Chat,
    Mail,
    Files,
}

impl Work {
    pub fn named(name: Option<&str>) -> Result<Self> {
        match name {
            None | Some("everything") => Ok(Self::Everything),
            Some("chat") => Ok(Self::Chat),
            Some("mail") => Ok(Self::Mail),
            Some("files") => Ok(Self::Files),
            Some(other) => Err(Error::new(format!(
                "`{other}` is no work: take everything, chat, mail or files"
            ))),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Plan {
    pub people: usize,
    pub seconds: u64,
    pub pause: Duration,
    pub work: Work,
    pub door: Door,
}

pub struct Crowd {
    everybody: Vec<Busy>,
}

#[derive(Clone)]
struct Busy {
    person: Person,
    sync: Client,
    folder: i64,
    room: String,
    address: String,
    neighbour: String,
}

type Action = (&'static str, fn(&Busy, Door, u64) -> Result<()>);

const CHAT: &[Action] = &[
    ("chat.read", read_talk),
    ("chat.read", read_talk),
    ("chat.home", read_chat),
    ("chat.say", write_talk),
];
const MAIL: &[Action] = &[
    ("mail.read", read_mail),
    ("mail.read", read_mail),
    ("mail.read", read_mail),
    ("mail.send", write_mail),
];
const FILES: &[Action] = &[
    ("files.open", open_files),
    ("files.open", open_files),
    ("files.upload", upload),
    ("files.sync", synchronise),
    ("files.sync", synchronise),
    ("home.open", open_home),
];

impl Crowd {
    pub fn gather(compose: &Compose, people: usize) -> Result<Self> {
        let numbers: Vec<usize> = (1..=people).collect();
        let mut everybody = Vec::new();
        for few in numbers.chunks(SIGNING_IN_AT_ONCE) {
            let arrived = thread::scope(|scope| {
                let arriving: Vec<_> = few
                    .iter()
                    .map(|number| scope.spawn(|| Person::sign_in(compose, *number, Door::Front)))
                    .collect();
                arriving
                    .into_iter()
                    .map(|one| {
                        one.join()
                            .unwrap_or_else(|_| Err(Error::new("a sign-in ended early")))
                    })
                    .collect::<Result<Vec<Person>>>()
            })?;
            everybody.extend(arrived);
        }
        let mut busy = Vec::new();
        for circle in everybody.chunks_mut(PEOPLE_IN_A_TALK) {
            busy.extend(seat(circle)?);
        }
        Ok(Self { everybody: busy })
    }

    pub fn work(&self, plan: Plan) -> Tally {
        let is_over = Arc::new(AtomicBool::new(false));
        let working: Vec<_> = self
            .everybody
            .iter()
            .take(plan.people)
            .cloned()
            .map(|busy| {
                let is_over = Arc::clone(&is_over);
                thread::spawn(move || keep_working(&busy, plan, &is_over))
            })
            .collect();
        sleep(Duration::from_secs(plan.seconds));
        is_over.store(true, Ordering::Relaxed);
        working.into_iter().fold(Tally::default(), |all, one| {
            all.join(one.join().unwrap_or_default())
        })
    }
}

fn seat(circle: &mut [Person]) -> Result<Vec<Busy>> {
    let Some((host, guests)) = circle.split_first() else {
        return Ok(Vec::new());
    };
    let guests: Vec<&Person> = guests.iter().collect();
    let room = talk_with(host, &guests, &format!("load-{}", unique()))?;
    let addresses = circle
        .iter()
        .map(|person| mail_address(person, Door::Front))
        .collect::<Result<Vec<String>>>()?;
    let count = circle.len();
    circle
        .iter_mut()
        .enumerate()
        .map(|(place, person)| {
            Ok(Busy {
                sync: person.for_syncing()?,
                folder: person.own_folder()?,
                person: person.clone(),
                room: room.clone(),
                address: addresses[place].clone(),
                neighbour: addresses[(place + 1) % count].clone(),
            })
        })
        .collect()
}

fn keep_working(busy: &Busy, plan: Plan, is_over: &AtomicBool) -> Tally {
    let mut tally = Tally::default();
    let mut dice = Dice::new(busy.person.number);
    sleep(dice.part_of(plan.pause));
    while !is_over.load(Ordering::Relaxed) {
        let (what, act) = chosen(plan.work, &mut dice);
        let begun = Instant::now();
        match act(busy, plan.door, dice.next()) {
            Ok(()) => tally.answered(what, begun.elapsed()),
            Err(error) => tally.failed(kind_of(&error.to_string())),
        }
        sleep(plan.pause / 2 + dice.part_of(plan.pause));
    }
    tally
}

fn chosen(work: Work, dice: &mut Dice) -> Action {
    let list = match work {
        Work::Chat => CHAT,
        Work::Mail => MAIL,
        Work::Files => FILES,
        Work::Everything => match dice.below(3) {
            0 => CHAT,
            1 => MAIL,
            _ => FILES,
        },
    };
    list[dice.below(list.len())]
}

pub fn kind_of(message: &str) -> String {
    let without_numbers = |text: &str| -> String {
        text.chars()
            .map(|sign| if sign.is_ascii_digit() { '0' } else { sign })
            .take(100)
            .collect()
    };
    match message.split_once(" answered ") {
        Some((what, rest)) => {
            let status: String = rest.chars().take(3).collect();
            format!("{} answered {status}", without_numbers(what))
        }
        None => without_numbers(message),
    }
}

fn read_talk(busy: &Busy, door: Door, _: u64) -> Result<()> {
    view(&busy.person, door, &busy.room).map(drop)
}

fn read_chat(busy: &Busy, door: Door, _: u64) -> Result<()> {
    let reply = busy.person.at(door).page("/apps/chat")?;
    expect(reply.is_success_or_redirect(), || {
        status_error("GET /apps/chat", &reply)
    })
}

fn write_talk(busy: &Busy, door: Door, dice: u64) -> Result<()> {
    let text = format!("Words number {dice}");
    say(
        &busy.person,
        door,
        &busy.room,
        &text,
        &unique_of(busy, dice),
    )
}

fn read_mail(busy: &Busy, door: Door, _: u64) -> Result<()> {
    view(&busy.person, door, "/apps/mail").map(drop)
}

fn write_mail(busy: &Busy, door: Door, dice: u64) -> Result<()> {
    let key = unique_of(busy, dice);
    send_mail(
        &busy.person,
        door,
        (&busy.address, &busy.neighbour),
        (&format!("Letter {key}"), &key),
    )
}

fn open_files(busy: &Busy, door: Door, _: u64) -> Result<()> {
    open(busy, door, "/files")
}

fn open_home(busy: &Busy, door: Door, _: u64) -> Result<()> {
    open(busy, door, "/home")
}

fn open(busy: &Busy, door: Door, path: &str) -> Result<()> {
    let reply = busy.person.at(door).page(path)?;
    expect(reply.status == 200, || {
        status_error(&format!("GET {path}"), &reply)
    })
}

fn upload(busy: &Busy, door: Door, dice: u64) -> Result<()> {
    let mut bytes = pattern(FILE_BYTES);
    bytes[..8].copy_from_slice(&dice.to_le_bytes());
    let name = format!("load-{}.bin", dice % 20);
    busy.person
        .put_file(door, busy.folder, &name, bytes)
        .map(drop)
}

fn synchronise(busy: &Busy, door: Door, _: u64) -> Result<()> {
    let path = format!("/remote.php/dav/files/{}/", busy.person.name);
    let reply = busy.sync.elsewhere(&super::place::address(door)).send(
        "PROPFIND",
        &path,
        &[("Depth", "1")],
        Vec::new(),
    )?;
    expect(reply.status == 207, || status_error("PROPFIND", &reply))
}

fn unique_of(busy: &Busy, dice: u64) -> String {
    format!("{}-{dice:x}-{}", busy.person.number, unique())
}

struct Dice(u64);

impl Dice {
    fn new(seed: usize) -> Self {
        Self(0x9E37_79B9_7F4A_7C15 ^ ((seed as u64 + 1) << 17))
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % end.max(1) as u64).unwrap_or(0)
    }

    fn part_of(&mut self, whole: Duration) -> Duration {
        whole.mul_f64(self.below(1000) as f64 / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faults_of_one_kind_are_counted_together() {
        let first = kind_of("PUT /files answered 503: busy, try again");
        let second = kind_of("PUT /files answered 503: something else");
        let other = kind_of("PUT /files answered 500: broken");

        assert_eq!(first, second);
        assert_ne!(first, other);
    }

    #[test]
    fn everybody_does_something_else_but_the_same_at_every_run() {
        let throws = |seed| {
            let mut dice = Dice::new(seed);
            (0..20).map(|_| dice.below(100)).collect::<Vec<_>>()
        };

        assert_eq!(throws(3), throws(3));
        assert_ne!(throws(3), throws(4));
        assert!(Work::named(Some("dance")).is_err());
    }
}
