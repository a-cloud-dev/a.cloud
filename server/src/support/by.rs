use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_core::iam::{By, Client};
use laravel::prelude::*;

use super::Account;
use crate::identity::login::Arrival;

pub fn client(request: &Request) -> Client {
    let arrival = Arrival::of(request);
    Client {
        address: arrival.ip,
        agent: arrival.user_agent,
    }
}

pub fn person(cloud: &Cloud, person: i64, client: Client) -> By<'_> {
    By::Person(Ctx::person(person, &cloud.iam), client)
}

#[derive(Clone)]
pub struct Operator {
    person: i64,
    client: Client,
}

impl Operator {
    pub const fn new(person: i64, client: Client) -> Self {
        Self { person, client }
    }

    pub fn arrived(account: &Account, request: &Request) -> Self {
        Self::new(account.user.id, client(request))
    }

    pub const fn id(&self) -> i64 {
        self.person
    }

    pub fn by<'a>(&self, cloud: &'a Cloud) -> By<'a> {
        person(cloud, self.person, self.client.clone())
    }
}
