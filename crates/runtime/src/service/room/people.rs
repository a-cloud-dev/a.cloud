use std::sync::Arc;

use super::{Room, State};
use crate::service::{
    Guest, Person,
    event::{Entry, Event},
    limits::{ServiceLimits, share_of},
    shared::Counted,
};

const MAX_NAME_BYTES: usize = 320;
const MAX_PASSWORD_BYTES: usize = 1_024;

impl Room {
    pub(crate) fn sign_in(self: &Arc<Self>, line: u64, name: String, password: String) {
        let is_sensible = (1..=MAX_NAME_BYTES).contains(&name.len())
            && (1..=MAX_PASSWORD_BYTES).contains(&password.len());
        let begun = is_sensible
            .then(|| self.state().begin_sign_in(line, &self.limits))
            .flatten();
        let Some((guest, counted)) = begun else {
            self.signed_in(line, None);
            return;
        };
        let room = self.clone();
        tokio::spawn(async move {
            let _turn = room.running_sign_ins.clone().acquire_owned().await.ok();
            let person = room.recognised(guest, name, password).await;
            {
                let mut state = room.state();
                state.sign_ins = state.sign_ins.saturating_sub(1);
                drop(counted);
                if let Some(found) = state.lines.get_mut(&line) {
                    found.is_signing_in = false;
                }
            }
            room.signed_in(line, person);
        });
    }

    async fn recognised(&self, guest: Guest, name: String, password: String) -> Option<Person> {
        let line = guest.connection;
        if !self.state().lines.contains_key(&line) {
            return None;
        }
        let host = self.host.clone();
        let asked = tokio::spawn(async move {
            let address = guest.address;
            host.sign_in(&name, &password, address).await
        });
        let person = asked.await.ok().flatten()?;
        self.welcome(line, person).await
    }

    fn signed_in(&self, line: u64, person: Option<Person>) {
        self.push(Event::SignedIn(Entry {
            connection: line,
            person: person.map(|person| person.id.to_string()),
        }));
    }

    async fn welcome(&self, line: u64, person: Person) -> Option<Person> {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.person = Some(person.clone());
            if let Some(place) = &mut found.place {
                self.shared.welcome(place, found.address);
            }
            found.stranger = None;
            found.is_introduced = true;
        }
        let is_welcome = self.is_welcome(line).await;
        if is_welcome {
            self.state().remember(line, self.limits.max_connections);
        }
        is_welcome.then_some(person)
    }

    pub(in crate::service) async fn is_welcome(&self, line: u64) -> bool {
        let Some(guest) = self.state().guest(line) else {
            return false;
        };
        let unwelcome = self.host.unwelcome(&[guest]).await;
        let is_welcome = unwelcome.is_ok_and(|lines| lines.is_empty());
        if !is_welcome {
            self.turn_away(line);
        }
        is_welcome
    }

    pub(in crate::service) fn audience(self: &Arc<Self>) -> Audience {
        let state = self.state();
        let lines = state.lines.iter().filter(|(_, line)| !line.is_worker);
        let guests = lines.filter_map(|(line, _)| state.guest(*line)).collect();
        drop(state);
        Audience {
            room: self.clone(),
            guests,
        }
    }
}

pub struct Audience {
    room: Arc<Room>,
    guests: Vec<Guest>,
}

impl Audience {
    pub fn guests(&self) -> &[Guest] {
        &self.guests
    }

    pub fn cut(&self, guest: &Guest) {
        self.room.turn_away(guest.connection);
    }
}

impl State {
    pub(super) fn guest(&self, line: u64) -> Option<Guest> {
        self.lines.get(&line).map(|found| Guest {
            connection: line,
            address: found.address,
            person: found.person.clone(),
            target: found.target.clone(),
        })
    }

    pub(super) fn signed_in(&self, line: u64) -> Option<Guest> {
        self.guest(line).filter(|guest| guest.person.is_some())
    }

    fn begin_sign_in(&mut self, line: u64, limits: &ServiceLimits) -> Option<(Guest, Counted)> {
        let is_full = self.sign_ins >= limits.max_sign_ins_waiting;
        let found = self.lines.get_mut(&line)?;
        if is_full
            || found.target.is_some()
            || !found.is_secure
            || found.is_signing_in
            || found.person.is_some()
        {
            return None;
        }
        let most = share_of(&limits.servers, limits.max_sign_ins_per_address);
        let counted = self.sign_ins_per_network.enter(found.address, most)?;
        found.is_signing_in = true;
        self.sign_ins += 1;
        self.guest(line).map(|guest| (guest, counted))
    }
}
