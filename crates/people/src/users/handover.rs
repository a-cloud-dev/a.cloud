use acloud_base::audit::Event;
use acloud_base::{BEING_DELETED, Error, Result, Tx};
use sqlx::PgConnection;

use super::deletion::{Fate, receiving, require_plain_account, shut};
use super::{Users, require_an_admin};
use crate::leaving::{self, Running, farewell_label};
use crate::{By, Destination};

const IS_OPEN: &str = "SELECT EXISTS (SELECT FROM users
    WHERE id = $1 AND (is_team OR NOT is_disabled))";

impl Users {
    pub async fn begin_hand_over(&self, by: &By<'_>, id: i64, fate: Fate) -> Result<()> {
        let to = receiving(&mut *self.base.connection().await?, fate).await?;
        let mut tx = self.base.begin();
        let is_caught = leaving::catch(tx.conn().await?, id).await?;
        tx.hold(&[id, to.owner]).await?;
        by.administer(&mut tx).await?;
        let c = tx.conn().await?;
        let to = receiving(c, fate).await?;
        match leaving::running(c, id).await? {
            None => self.leave(&mut tx, by, id, fate, to).await?,
            Some(running) if running.fate() == fate && !running.is_receiver_gone => {
                leaving::again(c, id).await?;
            }
            Some(running) if is_caught && running.is_receiver_gone => {
                require_open(c, to).await?;
                self.homes.require_room(&mut tx, id, to).await?;
                leaving::redirect(tx.conn().await?, id, fate, Some(to.owner)).await?;
            }
            Some(_) => return Err(Error::invalid("user", BEING_DELETED)),
        }
        tx.commit().await
    }

    async fn leave(
        &self,
        tx: &mut Tx,
        by: &By<'_>,
        id: i64,
        fate: Fate,
        to: Destination,
    ) -> Result<()> {
        require_plain_account(tx.conn().await?, id).await?;
        require_open(tx.conn().await?, to).await?;
        self.homes.require_room(tx, id, to).await?;
        let (username, display): (String, String) =
            sqlx::query_as("SELECT username, display_name FROM users WHERE id = $1")
                .bind(id)
                .fetch_one(tx.conn().await?)
                .await?;
        let label = farewell_label(&display, &username);
        let folder = self.homes.wrap(tx, id, &label).await?;
        let c = tx.conn().await?;
        let into = Destination {
            owner: to.owner,
            folder,
        };
        shut(c, id).await?;
        leaving::mark(c, id, by.account(), fate, Some(into)).await?;
        require_an_admin(c).await
    }

    pub(super) async fn give_up_hand_over(
        &self,
        tx: &mut Tx,
        (id, running): (i64, Running),
        event: Event,
    ) -> Result<()> {
        if !running.is_receiver_gone {
            return Err(Error::invalid("user", BEING_DELETED));
        }
        leaving::redirect(tx.conn().await?, id, Fate::Keep, None).await?;
        self.homes.close(tx, id).await?;
        acloud_base::audit::append(tx.conn().await?, &[event]).await
    }
}

async fn require_open(c: &mut PgConnection, to: Destination) -> Result<()> {
    let is_open: bool = sqlx::query_scalar(IS_OPEN)
        .bind(to.owner)
        .fetch_one(c)
        .await?;
    if is_open {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}
