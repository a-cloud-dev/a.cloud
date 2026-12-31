use acloud_base::audit::{Event, Outcome};
use acloud_base::{ADMINISTER, Ctx, Error, Gate, Result, Tx};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::managers::{self, Ability, ManagerKey, Reach};
use crate::users::lock_admin_set;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Client {
    pub address: String,
    pub agent: String,
}

#[derive(Clone)]
pub enum By<'a> {
    Person(Ctx<'a>, Client),
    System(&'static str),
    SigningIn(Client),
    Manager(&'a dyn Gate, ManagerKey, Client),
}

#[derive(Clone, Copy)]
pub struct Administrator<'a>(&'a By<'a>);

pub struct Managing<'a> {
    pub by: Administrator<'a>,
    pub reach: Option<Reach>,
}

impl Administrator<'_> {
    pub const fn id(self) -> Option<i64> {
        self.0.account()
    }

    pub fn event(self, action: &str) -> Event {
        self.0.event(action, Outcome::Ok)
    }
}

impl By<'_> {
    pub async fn begin_administering(
        &self,
        db: &PgPool,
    ) -> Result<(Transaction<'static, Postgres>, Administrator<'_>)> {
        let mut tx = db.begin().await?;
        let administrator = self.administering_first(&mut tx).await?;
        Ok((tx, administrator))
    }

    pub(crate) async fn administer(&self, tx: &mut Tx) -> Result<Administrator<'_>> {
        self.administering_first(tx.conn().await?).await
    }

    async fn administering_first(&self, tx: &mut PgConnection) -> Result<Administrator<'_>> {
        lock_admin_set(tx).await?;
        self.administering(tx).await
    }

    pub async fn administering(&self, tx: &mut PgConnection) -> Result<Administrator<'_>> {
        let (ctx, person) = match self {
            Self::Person(ctx, _) => (ctx, ctx.actor.account().ok_or(Error::Forbidden)?),
            Self::System(_) => return Ok(Administrator(self)),
            Self::SigningIn(_) | Self::Manager(..) => return Err(Error::Forbidden),
        };
        require_administrator(tx, ctx, person).await?;
        Ok(Administrator(self))
    }

    pub async fn managing(&self, tx: &mut PgConnection, ability: Ability) -> Result<Managing<'_>> {
        let Self::Manager(gate, key, _) = self else {
            let by = self.administering(tx).await?;
            return Ok(Managing { by, reach: None });
        };
        require_administrator(tx, &Ctx::person(key.maker, *gate), key.maker).await?;
        let reach = managers::standing(tx, key).await?;
        if !reach.may(ability) {
            return Err(Error::Forbidden);
        }
        Ok(Managing {
            by: Administrator(self),
            reach: Some(reach),
        })
    }

    pub(crate) const fn account(&self) -> Option<i64> {
        match self {
            Self::Person(ctx, _) => ctx.actor.account(),
            Self::SigningIn(_) | Self::System(_) | Self::Manager(..) => None,
        }
    }

    pub fn event(&self, action: &str, outcome: Outcome) -> Event {
        let client = match self {
            Self::Person(_, client) | Self::SigningIn(client) | Self::Manager(_, _, client) => {
                Some(client)
            }
            Self::System(_) => None,
        };
        let mut event = Event::new(self.account(), action, outcome);
        if let Some(client) = client {
            event.ip.clone_from(&client.address);
            event.user_agent.clone_from(&client.agent);
        }
        match self {
            Self::System(why) => (*why).clone_into(&mut event.actor_name),
            Self::Manager(_, key, _) => event.actor_name = key.named(),
            Self::Person(..) | Self::SigningIn(_) => {}
        }
        event
    }
}

async fn require_administrator(tx: &mut PgConnection, ctx: &Ctx<'_>, person: i64) -> Result<()> {
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR SHARE")
        .bind(person)
        .execute(&mut *tx)
        .await?;
    ctx.require(tx, ADMINISTER).await
}
