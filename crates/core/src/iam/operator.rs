use acloud_base::Ctx;
use acloud_people::managers::ManagerKey;

use super::{By, Client};
use crate::Cloud;

#[derive(Clone)]
enum Who {
    Person(i64),
    Key(ManagerKey),
}

#[derive(Clone)]
pub struct Operator {
    who: Who,
    client: Client,
}

impl Operator {
    pub const fn new(person: i64, client: Client) -> Self {
        Self {
            who: Who::Person(person),
            client,
        }
    }

    pub const fn with_key(key: ManagerKey, client: Client) -> Self {
        Self {
            who: Who::Key(key),
            client,
        }
    }

    pub const fn id(&self) -> i64 {
        match &self.who {
            Who::Person(person) => *person,
            Who::Key(key) => key.maker,
        }
    }

    pub const fn key(&self) -> Option<&ManagerKey> {
        match &self.who {
            Who::Person(_) => None,
            Who::Key(key) => Some(key),
        }
    }

    pub fn by<'a>(&self, cloud: &'a Cloud) -> By<'a> {
        let client = self.client.clone();
        match &self.who {
            Who::Person(person) => By::Person(Ctx::person(*person, &cloud.iam), client),
            Who::Key(key) => By::Manager(&cloud.iam, key.clone(), client),
        }
    }
}
