use acloud_core::Cloud;
use acloud_core::identity::Step;
use laravel::session::Session;
use serde::Serialize;
use serde::de::DeserializeOwned;

fn key(step: Step) -> String {
    format!("steps.{}", step.name())
}

pub async fn begin(
    session: &Session,
    cloud: &Cloud,
    step: Step,
    user_id: Option<i64>,
    content: &(impl Serialize + Sync),
) -> acloud_base::Result<()> {
    abandon(session, cloud, step).await?;
    let token = cloud.identity.steps.begin(step, user_id, content).await?;
    session.put(&key(step), token);
    Ok(())
}

pub async fn current<T>(
    session: &Session,
    cloud: &Cloud,
    step: Step,
) -> acloud_base::Result<Option<T>>
where
    T: DeserializeOwned + Send + Unpin + 'static,
{
    match session.get::<String>(&key(step)) {
        Some(token) => cloud.identity.steps.read(step, &token).await,
        None => Ok(None),
    }
}

pub async fn take<T>(session: &Session, cloud: &Cloud, step: Step) -> acloud_base::Result<Option<T>>
where
    T: DeserializeOwned + Send + Unpin + 'static,
{
    match session.pull::<String>(&key(step)) {
        Some(token) => cloud.identity.steps.take(step, &token).await,
        None => Ok(None),
    }
}

pub async fn abandon(session: &Session, cloud: &Cloud, step: Step) -> acloud_base::Result<()> {
    match session.pull::<String>(&key(step)) {
        Some(token) => cloud.identity.steps.drop(&token).await,
        None => Ok(()),
    }
}
