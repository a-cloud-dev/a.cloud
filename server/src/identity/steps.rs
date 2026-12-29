use acloud_base::Result;
use acloud_core::Cloud;
use acloud_core::identity::Step;
use laravel::session::Session;
use serde::Serialize;
use serde::de::DeserializeOwned;

pub async fn begin(
    session: &Session,
    cloud: &Cloud,
    step: Step,
    user_id: Option<i64>,
    content: &(impl Serialize + Sync),
) -> Result<()> {
    let steps = &cloud.identity.steps;
    steps.begin(step, &session.id(), user_id, content).await
}

pub async fn current<T>(session: &Session, cloud: &Cloud, step: Step) -> Result<Option<T>>
where
    T: DeserializeOwned + Send + Unpin + 'static,
{
    cloud.identity.steps.read(step, &session.id()).await
}

pub async fn take<T>(session: &Session, cloud: &Cloud, step: Step) -> Result<Option<T>>
where
    T: DeserializeOwned + Send + Unpin + 'static,
{
    cloud.identity.steps.take(step, &session.id()).await
}

pub async fn take_of<T>(
    session: &Session,
    cloud: &Cloud,
    step: Step,
    user_id: i64,
) -> Result<Option<T>>
where
    T: DeserializeOwned + Send + Unpin + 'static,
{
    let steps = &cloud.identity.steps;
    steps.take_of(step, &session.id(), user_id).await
}

pub async fn abandon(session: &Session, cloud: &Cloud, step: Step) -> Result<()> {
    cloud.identity.steps.drop(step, &session.id()).await
}
