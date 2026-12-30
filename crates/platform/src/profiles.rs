use acloud_core::iam::Iam;
use acloud_people::By;
use acloud_people::Client;
use acloud_people::position::{Changeable, PositionChange, changeable, set_through_app};
use acloud_rights::zones::is_app_closed_in;
use acloud_rights::{Error, Principal, Result as CapabilityResult};
use acloud_runtime::{Fault, Press, Val};
use async_trait::async_trait;
use sqlx::PgPool;

use crate::capability::{About, Answer, Call, Capability, Turn, Wire, calls};
use crate::convert::{field, optional, optional_text, record};

const MAX_ASKED: usize = 200;
const ADMINISTRATION: &str = "admin";

impl Wire for PositionChange {
    fn read(value: &Val) -> Result<Self, Fault> {
        let part = |name| Ok(optional_text(field(value, name)?)?.map(str::to_owned));
        Ok(Self {
            title: part("title")?,
            department: part("department")?,
        })
    }
}

calls! { pub(crate) enum ProfileCall {
    reading "allowed" => Allowed { people: Vec<String> },
    "set-position" => SetPosition { person: String, change: PositionChange },
} }

fn allowed(found: Changeable) -> Val {
    record(vec![
        ("title", Val::Bool(found.title)),
        ("department", Val::Bool(found.department)),
    ])
}

pub(crate) struct Profiles {
    pub(crate) db: PgPool,
    pub(crate) iam: Iam,
}

fn at_the_app(
    principal: &Principal,
    calling_app: Option<&str>,
    is_guest: bool,
) -> CapabilityResult<i64> {
    match principal {
        Principal::User(person) if calling_app.is_none() && !is_guest => Ok(*person),
        _ => Err(Error::Denied),
    }
}

impl Profiles {
    fn by(&self, person: i64, press: Option<&Press>) -> By<'_> {
        let client = press.map_or_else(Client::default, |press| Client {
            address: press.address.clone(),
            agent: press.agent.clone(),
        });
        By::Person(acloud_base::Ctx::person(person, &self.iam), client)
    }

    async fn require_open_from(&self, zone: &str) -> CapabilityResult<()> {
        let mut c = self.db.acquire().await?;
        if is_app_closed_in(&mut c, ADMINISTRATION, zone).await? {
            return Err(Error::Denied);
        }
        Ok(())
    }

    async fn allowed(&self, person: i64, people: &[String]) -> Answer {
        if people.len() > MAX_ASKED {
            return Err(Error::Limit("at most 200 people at once".into()));
        }
        let asked: Vec<Option<i64>> = people.iter().map(|id| id.parse().ok()).collect();
        let known: Vec<i64> = asked.iter().flatten().copied().collect();
        let found = changeable(&self.db, &self.by(person, None), &known).await?;
        let answers = asked
            .into_iter()
            .map(|id| optional(id.and_then(|id| found.get(&id).copied()).map(allowed)));
        Ok(Some(Val::List(answers.collect())))
    }
}

#[async_trait]
impl Capability for Profiles {
    const ABOUT: About = About {
        name: "profiles",
        wit: include_str!("../wit/profiles.wit"),
    };
    type Call = ProfileCall;

    async fn call(&self, turn: &mut Turn<'_>, call: ProfileCall) -> Answer {
        let by = at_the_app(&turn.call.principal, turn.caller, turn.is_guest)?;
        if !call.is_reading() && turn.by_hand.is_none() {
            return Err(Error::Denied);
        }
        self.require_open_from(turn.zone).await?;
        match call {
            ProfileCall::Allowed { people } => self.allowed(by, &people).await,
            ProfileCall::SetPosition { person, change } => {
                if turn.transaction.is_open() {
                    return Err(Error::Invalid("not inside a transaction".into()));
                }
                let person = person.parse().map_err(|_| Error::NotFound)?;
                let app = &turn.call.plugin;
                set_through_app(&self.db, &self.by(by, turn.by_hand), app, person, &change).await?;
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_person_at_the_app_itself_gets_through() {
        let ada = Principal::User(7);
        let service = Principal::Service("chart".into());

        assert_eq!(at_the_app(&ada, None, false), Ok(7));
        assert_eq!(at_the_app(&ada, Some("other"), false), Err(Error::Denied));
        assert_eq!(at_the_app(&ada, None, true), Err(Error::Denied));
        assert_eq!(at_the_app(&service, None, false), Err(Error::Denied));
    }
}
