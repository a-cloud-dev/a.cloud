use acloud_base::audit::{Event, Outcome};
use acloud_base::{Ctx, Error, Result};
use sqlx::PgConnection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub address: String,
    pub agent: String,
}

#[derive(Clone)]
pub enum By<'a> {
    Person(Ctx<'a>, Client),
    System(&'static str),
    SigningIn(Client),
}

impl By<'_> {
    pub(crate) async fn require_administration(&self, c: &mut PgConnection) -> Result<()> {
        match self {
            Self::Person(ctx, _) => ctx.require(c, "iam.manage").await,
            Self::System(_) => Ok(()),
            Self::SigningIn(_) => Err(Error::Forbidden),
        }
    }

    pub(crate) const fn account(&self) -> Option<i64> {
        match self {
            Self::Person(ctx, _) => ctx.actor.account(),
            Self::SigningIn(_) | Self::System(_) => None,
        }
    }

    pub(crate) fn event(&self, action: &str, outcome: Outcome) -> Event {
        let client = match self {
            Self::Person(_, client) | Self::SigningIn(client) => Some(client),
            Self::System(_) => None,
        };
        let mut event = Event::new(self.account(), action, outcome);
        if let Some(client) = client {
            event.ip.clone_from(&client.address);
            event.user_agent.clone_from(&client.agent);
        }
        if let Self::System(why) = self {
            event.actor_name = (*why).to_owned();
        }
        event
    }
}
