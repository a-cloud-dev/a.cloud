use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_core::iam::{By, Client};
use laravel::prelude::*;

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
