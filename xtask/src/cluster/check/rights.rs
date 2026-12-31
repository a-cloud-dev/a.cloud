use super::{AT_ONCE, Ground, eventually};
use crate::cluster::far::Far;
use crate::cluster::people::Person;
use crate::cluster::place::Door;
use crate::error::{Error, Result};
use crate::smoke::http::Client;
use crate::smoke::steps::status_error;
use crate::smoke::{expect, pattern, unique};
use serde_json::json;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);
const ONE_REQUEST: Duration = Duration::from_secs(3);
const HOW_LONG_CUT: Duration = Duration::from_secs(15);
const MENDED: Duration = Duration::from_secs(40);
const STRICT: usize = 24;
const TOO_SHORT: usize = 14;

struct Shared {
    owner: Person,
    guest: Person,
    path: String,
    share: i64,
}

impl Shared {
    fn new(ground: &Ground) -> Result<Self> {
        let mut owner = ground.person(4)?;
        let guest = ground.person(5)?;
        let folder = owner.own_folder()?;
        let name = format!("shared-{}.bin", unique());
        let id = owner.put_file(Door::Front, folder, &name, pattern(1000))?;
        let body = json!({"grantee": {"kind": "user", "id": guest.id}, "role": "viewer",
            "expiresAt": null, "password": null});
        let reply = owner
            .client
            .fetch("POST", &format!("/files/{id}/shares"), Some(&body))?;
        let share = reply.json()?["id"]
            .as_i64()
            .ok_or_else(|| Error::new(status_error("sharing", &reply)))?;
        let shared = Self {
            owner,
            guest,
            path: format!("/files/{id}/content"),
            share,
        };
        for number in &ground.servers {
            shared.wait_until_read(Door::Server(*number))?;
        }
        Ok(shared)
    }

    fn wait_until_read(&self, door: Door) -> Result<()> {
        eventually(PATIENCE, || Ok(reads(&mut self.guest.at(door), &self.path)))?
            .map(drop)
            .ok_or_else(|| Error::new(format!("{door:?} never let the guest read")))
    }

    fn take_back(&self, door: Door) -> Result<()> {
        let path = format!("/shares/{}", self.share);
        let reply = self.owner.at(door).fetch("DELETE", &path, None)?;
        expect(reply.is_success_or_redirect(), || {
            status_error("taking the share back", &reply)
        })
    }
}

fn reads(client: &mut Client, path: &str) -> bool {
    client
        .send("GET", path, &[("Accept", "application/json")], Vec::new())
        .is_ok_and(|reply| reply.status == 200)
}

fn gone_everywhere(ground: &Ground, person: &Person, path: &str) -> Result<String> {
    let begun = Instant::now();
    let mut slowest = Duration::ZERO;
    let mut open: Vec<usize> = ground.servers.clone();
    while !open.is_empty() && begun.elapsed() < PATIENCE {
        open.retain(|number| {
            let is_open = reads(&mut person.at(Door::Server(*number)), path);
            if is_open {
                slowest = begun.elapsed();
            }
            is_open
        });
    }
    expect(open.is_empty(), || {
        format!(
            "still open on servers {open:?} after {} s",
            PATIENCE.as_secs()
        )
    })?;
    expect(slowest <= AT_ONCE, || {
        format!("the last server closed only after {slowest:.1?}")
    })?;
    Ok(format!("last read {slowest:.1?} after it"))
}

pub fn share(ground: &Ground) -> Result<String> {
    let shared = Shared::new(ground)?;
    shared.take_back(ground.door(0))?;
    gone_everywhere(ground, &shared.guest, &shared.path)
}

pub fn suspension(ground: &Ground) -> Result<String> {
    let person = ground.person(6)?;
    for number in &ground.servers {
        expect(
            reads(&mut person.at(Door::Server(*number)), "/account"),
            || format!("server {number} does not know the person"),
        )?;
    }
    let admin = ground.person(0)?;
    let path = format!("/admin/users/{}/suspension", person.id);
    let suspend = |is_suspended: bool| {
        let body = json!({"isSuspended": is_suspended});
        let reply = admin.at(ground.door(0)).visit("PUT", &path, &body)?;
        expect(reply.is_success_or_redirect(), || {
            status_error("suspending", &reply)
        })
    };
    suspend(true)?;
    let found = gone_everywhere(ground, &person, "/account");
    suspend(false)?;
    found
}

pub fn sessions(ground: &Ground) -> Result<String> {
    let person = Person::sign_in(&ground.compose, 7, ground.door(0))?;
    for number in &ground.servers {
        expect(
            reads(&mut person.at(Door::Server(*number)), "/account"),
            || format!("server {number} does not know the session of another"),
        )?;
    }
    let reply = person
        .at(ground.door(1))
        .visit("POST", "/logout", &json!({}))?;
    expect(reply.is_success_or_redirect(), || {
        status_error("signing out", &reply)
    })?;
    gone_everywhere(ground, &person, "/account")
}

pub fn password_rule(ground: &Ground) -> Result<String> {
    let admin = ground.person(0)?;
    let set = |least: usize| {
        let body = json!({"minLength": least});
        let reply =
            admin
                .at(ground.door(0))
                .visit("PUT", "/admin/security/password-policy", &body)?;
        expect(reply.is_success_or_redirect(), || {
            status_error("the password rule", &reply)
        })
    };
    let before = least_length(&admin)?;
    set(STRICT)?;
    std::thread::sleep(AT_ONCE);
    let lax: Vec<usize> = ground
        .servers
        .iter()
        .copied()
        .filter(|number| takes_short(&admin, *number))
        .collect();
    set(before)?;
    expect(lax.is_empty(), || {
        format!(
            "servers {lax:?} still take {TOO_SHORT} characters where {STRICT} are the rule; they learn it at their next start"
        )
    })?;
    Ok(format!("{TOO_SHORT} characters refused everywhere"))
}

fn least_length(admin: &Person) -> Result<usize> {
    let page = admin.at(Door::Front).page("/account")?.json()?;
    page["props"]["passwordMinLength"]
        .as_u64()
        .and_then(|least| usize::try_from(least).ok())
        .ok_or_else(|| Error::new("no page says how long a password must be"))
}

fn takes_short(admin: &Person, number: usize) -> bool {
    let password: String = unique().chars().take(TOO_SHORT).collect();
    let body = json!({"username": format!("short-{}", unique()), "password": password});
    admin
        .at(Door::Server(number))
        .fetch("POST", "/admin/users", Some(&body))
        .is_ok_and(|reply| reply.is_success_or_redirect())
}

pub fn cut(ground: &Ground) -> Result<String> {
    let far = Far::begin(&ground.compose, ground.servers[ground.servers.len() - 1])?;
    let found = cut_off(ground, &far);
    far.end()?;
    found
}

fn cut_off(ground: &Ground, far: &Far) -> Result<String> {
    let shared = Shared::new(ground)?;
    let mut guest = shared
        .guest
        .at(Door::Server(far.number))
        .waiting_at_most(ONE_REQUEST);
    far.relay.cut(true);
    let begun = Instant::now();
    shared.take_back(ground.door(0))?;
    let mut last_read = Duration::ZERO;
    while begun.elapsed() < HOW_LONG_CUT {
        let asked = begun.elapsed();
        if reads(&mut guest, &shared.path) {
            last_read = asked;
        }
    }
    far.relay.cut(false);
    expect(last_read <= AT_ONCE, || {
        format!("it still answered {last_read:.1?} after the cut")
    })?;
    let path = "/account";
    let back = eventually(MENDED, || Ok(reads(&mut guest, path)))?
        .ok_or_else(|| Error::new("it does not serve again after the line is mended"))?;
    expect(!reads(&mut guest, &shared.path), || {
        "it opened the withdrawn share again after the line was mended".to_owned()
    })?;
    Ok(format!(
        "last read {last_read:.1?} after the cut, serving again after {back:.1?}"
    ))
}
