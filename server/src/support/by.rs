use acloud_base::Ctx;
use acloud_core::Cloud;
pub use acloud_core::iam::Operator;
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

pub fn operator(account: &Account, request: &Request) -> Operator {
    Operator::new(account.user.id, client(request))
}
