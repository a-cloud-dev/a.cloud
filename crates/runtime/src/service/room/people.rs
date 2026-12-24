use std::sync::Arc;

use super::{Room, State};
use crate::service::{
    Guest, Person,
    event::{Entry, Event},
};

impl Room {
    pub(crate) fn sign_in(self: &Arc<Self>, line: u64, name: String, password: String) {
        let Some(guest) = self.state().begin_sign_in(line) else {
            self.signed_in(line, None);
            return;
        };
        let room = self.clone();
        tokio::spawn(async move {
            let _turn = room.running_sign_ins.clone().acquire_owned().await.ok();
            let host = room.host.clone();
            let address = guest.address;
            let asked = tokio::spawn(async move { host.sign_in(&name, &password, address).await });
            let person = match asked.await.ok().flatten() {
                Some(person) => room.welcome(line, person).await,
                None => None,
            };
            if let Some(found) = room.state().lines.get_mut(&line) {
                found.is_signing_in = false;
            }
            room.signed_in(line, person);
        });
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
            found.is_identified = true;
        }
        self.is_welcome(line).await.then_some(person)
    }

    pub(in crate::service) async fn is_welcome(&self, line: u64) -> bool {
        let Some(guest) = self.state().guest(line) else {
            return false;
        };
        let unwelcome = self.host.unwelcome(&[guest]).await;
        let is_welcome = unwelcome.is_ok_and(|lines| lines.is_empty());
        if !is_welcome {
            self.cut(line);
        }
        is_welcome
    }

    pub(in crate::service) async fn review(&self) -> Result<(), String> {
        let guests: Vec<Guest> = {
            let state = self.state();
            let lines = state.lines.keys();
            lines.filter_map(|line| state.guest(*line)).collect()
        };
        if !guests.is_empty() {
            for line in self.host.unwelcome(&guests).await? {
                self.cut(line);
            }
        }
        Ok(())
    }
}

impl State {
    fn guest(&self, line: u64) -> Option<Guest> {
        self.lines.get(&line).map(|found| Guest {
            connection: line,
            address: found.address,
            person: found.person.clone(),
        })
    }

    pub(super) fn signed_in(&self, line: u64) -> Option<Guest> {
        self.guest(line).filter(|guest| guest.person.is_some())
    }

    fn begin_sign_in(&mut self, line: u64) -> Option<Guest> {
        let found = self.lines.get_mut(&line)?;
        if !found.is_secure || found.is_signing_in || found.person.is_some() {
            return None;
        }
        found.is_signing_in = true;
        self.guest(line)
    }
}
