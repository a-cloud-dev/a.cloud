use acloud_base::{ADMINISTER, Ctx, Error, Result};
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

#[derive(Clone, Copy, Debug)]
pub struct Administrator(Option<i64>);

impl Administrator {
    pub const fn id(self) -> Option<i64> {
        self.0
    }
}

impl By<'_> {
    pub async fn administering(&self, tx: &mut PgConnection) -> Result<Administrator> {
        let (ctx, person) = match self {
            Self::Person(ctx, _) => (ctx, ctx.actor.account().ok_or(Error::Forbidden)?),
            Self::System(_) => return Ok(Administrator(None)),
            Self::SigningIn(_) => return Err(Error::Forbidden),
        };
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR SHARE")
            .bind(person)
            .execute(&mut *tx)
            .await?;
        ctx.require(tx, ADMINISTER).await?;
        Ok(Administrator(Some(person)))
    }
}
