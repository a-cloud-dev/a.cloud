use crate::iam::By;
use crate::teams::Teams;
use crate::users::Users;
use crate::users::deletion::Fate;
use crate::{Cloud, Result};
use acloud_people::leaving::Steps;

const OWNED: &str = "SELECT count(*) FROM nodes WHERE owner_id = $1";
const ROOT_AND_WRAPPER: i64 = 2;
const A_FEW: i64 = 3;
const TEST: By<'static> = By::System("test");

pub async fn erase(users: &Users, person: i64) -> Result<()> {
    users.begin_purge(&TEST, person, None).await?;
    users.steps().finish(person).await
}

pub async fn remove_and_erase(users: &Users, person: i64) -> Result<()> {
    users.remove(&TEST, person, Fate::Keep, 1).await?;
    erase(users, person).await
}

pub async fn erase_expired(users: &Users, retention_days: i64) -> Result<u64> {
    let expired = users.begin_expired(retention_days).await?;
    if let Some((_, error)) = expired.failed.into_iter().next() {
        return Err(error);
    }
    for account in users.deleted().await? {
        if account.leaving.is_some() {
            users.steps().finish(account.user.id).await?;
        }
    }
    Ok(expired.begun)
}

pub async fn erase_team_folder(teams: &Teams, users: &Users, id: i64) -> Result<()> {
    let account = teams.begin_purge(&TEST, id).await?;
    users.steps().finish(account).await
}

pub async fn hand_all_but_arrive(cloud: &Cloud, person: i64) -> Result<()> {
    let steps = Steps {
        most: A_FEW,
        ..cloud.users.steps()
    };
    while sqlx::query_scalar::<_, i64>(OWNED)
        .bind(person)
        .fetch_one(&cloud.db)
        .await?
        > ROOT_AND_WRAPPER
    {
        steps.step(Some(person)).await?;
    }
    Ok(())
}
