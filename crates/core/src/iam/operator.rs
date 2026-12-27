use acloud_base::Ctx;

use super::{By, Client};
use crate::Cloud;

#[derive(Clone)]
pub struct Operator {
    person: i64,
    client: Client,
}

impl Operator {
    pub const fn new(person: i64, client: Client) -> Self {
        Self { person, client }
    }

    pub const fn id(&self) -> i64 {
        self.person
    }

    pub fn by<'a>(&self, cloud: &'a Cloud) -> By<'a> {
        By::Person(Ctx::person(self.person, &cloud.iam), self.client.clone())
    }
}
