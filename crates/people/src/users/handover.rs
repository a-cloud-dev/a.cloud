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
        self.hand(&mut tx, by, (id, fate), is_caught).await?;
        tx.commit().await
    }

    async fn hand(
        &self,
        tx: &mut Tx,
        by: &By<'_>,
        (id, fate): (i64, Fate),
        is_caught: bool,
    ) -> Result<()> {
        let to = receiving(tx.conn().await?, fate).await?;
        let Some(running) = leaving::running(tx.conn().await?, id).await? else {
            return self.leave(tx, by, (id, fate), to).await;
        };
        if running.fate() == fate && !running.is_receiver_gone {
            return leaving::again(tx.conn().await?, id).await;
        }
        if !is_caught {
            return Err(Error::invalid("user", BEING_DELETED));
        }
        self.send_elsewhere(tx, (id, fate), &running, to).await
    }

    async fn send_elsewhere(
        &self,
        tx: &mut Tx,
        (id, fate): (i64, Fate),
        running: &Running,
        to: Destination,
    ) -> Result<()> {
        require_a_way_out(running)?;
        require_open(tx.conn().await?, to).await?;
        self.homes.require_room(tx, id, to).await?;
        leaving::redirect(tx.conn().await?, id, fate, Some(to.owner)).await
    }

    async fn leave(
        &self,
        tx: &mut Tx,
        by: &By<'_>,
        (id, fate): (i64, Fate),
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
        require_a_way_out(&running)?;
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

fn require_a_way_out(running: &Running) -> Result<()> {
    if running.is_receiver_gone {
        Ok(())
    } else {
        Err(Error::invalid("user", BEING_DELETED))
    }
}
