use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_people::{By, Client};

use crate::identity::login::Arrival;

pub fn by(cloud: &Cloud, person: i64, arrival: Arrival) -> By<'_> {
    let client = Client {
        address: arrival.ip,
        agent: arrival.user_agent,
    };
    By::Person(Ctx::person(person, &cloud.iam), client)
}
