use acloud_base::Ctx;
use acloud_base::passwords::hash_new_password;
use acloud_people::invitations::{self, Invitation, NewInvitation};
use acloud_people::users::User;
use acloud_people::{By, Client};

use crate::{Cloud, Result};

pub async fn invite(
    cloud: &Cloud,
    actor: i64,
    new: NewInvitation<'_>,
) -> Result<(Invitation, String)> {
    let client = Client {
        address: String::new(),
        agent: String::new(),
    };
    let by = By::Person(Ctx::person(actor, &cloud.iam), client);
    let mut tx = cloud.base.begin();
    let made = invitations::invite(&mut tx, &by, new).await?;
    tx.commit().await?;
    Ok(made)
}

pub async fn open(cloud: &Cloud, token: &str) -> Result<Invitation> {
    invitations::open(&mut *cloud.base.connection().await?, token).await
}

pub async fn pending(cloud: &Cloud) -> Result<Vec<Invitation>> {
    invitations::pending(&mut *cloud.base.connection().await?).await
}

pub async fn accept(cloud: &Cloud, token: &str, username: &str, password: &str) -> Result<User> {
    let hashed = hash_new_password(&cloud.db, password.to_owned()).await?;
    let mut tx = cloud.base.begin();
    let user = invitations::accept(&mut tx, cloud.users.homes(), token, username, &hashed).await?;
    tx.commit().await?;
    Ok(user)
}

pub async fn revoke(cloud: &Cloud, id: i64) -> Result<()> {
    let mut tx = cloud.base.begin();
    invitations::revoke(&mut tx, &By::System("test"), &[id]).await?;
    tx.commit().await
}
