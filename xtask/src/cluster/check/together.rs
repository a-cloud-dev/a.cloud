use super::{AT_ONCE, Ground, eventually};
use crate::cluster::apps::{encoded, say, talk_with, view};
use crate::cluster::listen::Listener;
use crate::cluster::people::Person;
use crate::cluster::place::Door;
use crate::error::{Error, Result};
use crate::smoke::assets::local_references;
use crate::smoke::steps::status_error;
use crate::smoke::{expect, unique};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Duration;

const LONGEST: Duration = Duration::from_secs(20);
const INDEXED: Duration = Duration::from_secs(90);

pub fn news(ground: &Ground) -> Result<String> {
    let host = ground.person(1)?;
    let guest = ground.person(2)?;
    let mark = unique();
    let room = talk_with(&host, &[&guest], &mark)?;
    let listeners = ground
        .servers
        .iter()
        .map(|number| {
            let door = Door::Server(*number);
            let props = view(&guest, door, &room)?;
            let listener = Listener::to_app(&guest, door, &props)?;
            listener
                .wait_for(LONGEST, |one| one.event == "hello")
                .ok_or_else(|| Error::new(format!("server {number} greets nobody")))?;
            Ok((*number, listener))
        })
        .collect::<Result<Vec<_>>>()?;
    say(&host, ground.door(0), &room, "Is anybody there?", &mark)?;
    let mut slowest = Duration::ZERO;
    for (number, listener) in &listeners {
        let (_, took) = listener
            .wait_for(LONGEST, |one| one.event == "message")
            .ok_or_else(|| Error::new(format!("an open page of server {number} heard nothing")))?;
        slowest = slowest.max(took);
    }
    expect(slowest <= AT_ONCE, || {
        format!("the last page heard it after {slowest:.1?}")
    })?;
    Ok(format!("the last page heard it after {slowest:.1?}"))
}

struct Seat {
    person: Person,
    door: Door,
    listener: Listener,
    member: String,
    path: String,
}

impl Seat {
    fn take(person: Person, door: Door, edit: &str) -> Result<Self> {
        let props = view(&person, door, edit)?;
        let room = &props["data"]["room"];
        expect(!room.is_null(), || "the page has no room".to_owned())?;
        let path = format!("/apps/wiki/live/room/{}", plain(room));
        let listener = Listener::to_app(&person, door, &props)?;
        let (hello, _) = listener
            .wait_for(LONGEST, |one| one.event == "hello")
            .ok_or_else(|| Error::new("the stream greets nobody"))?;
        let body =
            json!({"stream": hello.data, "digest": props["plugin"]["digest"], "after": null});
        let reply = person
            .at(door)
            .fetch("POST", &format!("{path}/join"), Some(&body))?;
        let member = reply.json()?["member"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::new(status_error("joining the room", &reply)))?;
        Ok(Self {
            person,
            door,
            listener,
            member,
            path,
        })
    }

    fn tell(&self, what: &str, body: &Value) -> Result<()> {
        let path = format!("{}/{what}", self.path);
        let reply = self.person.at(self.door).fetch("POST", &path, Some(body))?;
        expect(reply.is_success_or_redirect(), || {
            status_error(&path, &reply)
        })
    }

    fn hears(&self, words: &str) -> Result<Duration> {
        self.listener
            .wait_for(LONGEST, |one| one.data.contains(words))
            .map(|(_, took)| took)
            .ok_or_else(|| Error::new(format!("{:?} never heard of the other", self.door)))
    }
}

fn plain(id: &Value) -> String {
    id.as_str().map_or_else(|| id.to_string(), str::to_owned)
}

pub fn rooms(ground: &Ground) -> Result<String> {
    let host = ground.person(1)?;
    let guest = ground.person(2)?;
    let edit = new_page(&host)?;
    let first = Seat::take(host, ground.door(0), &edit)?;
    let second = Seat::take(guest, ground.door(1), &edit)?;
    let (here, drawn) = (format!("here-{}", unique()), format!("drawn-{}", unique()));
    first.tell("presence", &json!({"member": first.member, "state": here}))?;
    let seen = second.hears(&here)?;
    second.tell("signal", &json!({"member": second.member, "data": drawn}))?;
    let heard = first.hears(&drawn)?;
    let slowest = seen.max(heard);
    first.tell("leave", &json!({"member": first.member}))?;
    second.tell("leave", &json!({"member": second.member}))?;
    expect(slowest <= AT_ONCE, || {
        format!("they saw each other only after {slowest:.1?}")
    })?;
    Ok(format!("they saw each other after {slowest:.1?}"))
}

fn new_page(host: &Person) -> Result<String> {
    let key: String = format!("P{}", unique())
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_uppercase();
    let key: String = key.chars().rev().take(8).collect();
    let space = json!({"key": key, "name": "Proof", "default_role": "edit", "starter": "blank"});
    let made = moved_to(host, "/apps/wiki/spaces", &space)?;
    let props = view(host, Door::Front, &made)?;
    let id = &props["data"]["space"]["id"];
    expect(!id.is_null(), || format!("{made} does not name its space"))?;
    let page = json!({"space": id, "title": "Together"});
    moved_to(host, "/apps/wiki/pages", &page)
}

fn moved_to(person: &Person, path: &str, body: &Value) -> Result<String> {
    let reply = person.at(Door::Front).visit("POST", path, body)?;
    let target = reply
        .header("location")
        .ok_or_else(|| Error::new(status_error(path, &reply)))?;
    Ok(target
        .find("/apps/")
        .map_or(target, |at| &target[at..])
        .to_owned())
}

const AS_A_BROWSER: [(&str, &str); 1] = [("accept-encoding", "gzip")];

pub fn page_files(ground: &Ground) -> Result<String> {
    let person = ground.person(1)?;
    let mut wanted = BTreeSet::new();
    for number in &ground.servers {
        let mut client = person.at(Door::Server(*number));
        let page = client.load_html("/home")?;
        wanted.extend(local_references(&String::from_utf8_lossy(&page.body)));
        for app in ["/apps/chat", "/apps/mail"] {
            if let Ok(props) = view(&person, Door::Server(*number), app)
                && let Some(bundle) = props["plugin"]["bundle"].as_str()
            {
                wanted.insert(bundle.to_owned());
            }
        }
    }
    expect(!wanted.is_empty(), || "the pages name no file".to_owned())?;
    let mut missing = Vec::new();
    for number in &ground.servers {
        for path in &wanted {
            let reply =
                person
                    .at(Door::Server(*number))
                    .send("GET", path, &AS_A_BROWSER, Vec::new())?;
            if reply.status != 200 {
                missing.push(format!("{path} on server {number}: {}", reply.status));
            }
        }
    }
    expect(missing.is_empty(), || {
        format!("{} missing, first {}", missing.len(), missing[0])
    })?;
    Ok(format!("{} files on every server", wanted.len()))
}

pub fn search(ground: &Ground) -> Result<String> {
    let mut person = ground.person(8)?;
    let folder = person.own_folder()?;
    let word: String = unique()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let word = format!("quokka{word}");
    let text = format!("A generated text about the {word}.").into_bytes();
    person.put_file(ground.door(0), folder, &format!("{word}.txt"), text)?;
    let path = format!("/search/full?q={}", encoded(&word));
    let mut slowest = Duration::ZERO;
    for number in &ground.servers {
        let mut client = person.at(Door::Server(*number));
        let took = eventually(INDEXED, || {
            let reply = client.fetch("GET", &path, None)?;
            Ok(reply.status == 200 && reply.json()?["files"].to_string().contains(&word))
        })?
        .ok_or_else(|| Error::new(format!("server {number} does not find the file")))?;
        slowest = slowest.max(took);
    }
    Ok(format!("found everywhere after {slowest:.1?} at most"))
}
