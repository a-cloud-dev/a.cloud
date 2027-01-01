use acloud_api::AppAuthorQuestionView;
use acloud_apps::authors::{AuthorAnswer, answer_author, question};
use acloud_core::Cloud;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::Result;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::support::Account;
use crate::support::by;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthorInput {
    #[validate(required)]
    old_key: String,
    #[validate(required)]
    new_key: String,
    accepts: bool,
}

pub(super) async fn asked(cloud: &Cloud, id: &str) -> Result<Option<AppAuthorQuestionView>> {
    let found = question(&mut *cloud.connection().await?, id).await?;
    Ok(found.map(|found| AppAuthorQuestionView {
        source: found.registry,
        old_key: found.from_key,
        new_key: found.to_key,
        is_declined: found.is_declined,
    }))
}

pub(crate) async fn answer(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<String>,
    cloud: Inject<Cloud>,
    input: ValidRequest<AuthorInput>,
) -> Result<Redirect> {
    let (input, arrived) = input.into_parts();
    let operator = by::operator(&account, &arrived);
    let answer = AuthorAnswer {
        app: &id,
        old_key: &input.old_key,
        new_key: &input.new_key,
        accepts: input.accepts,
    };
    let mut tx = cloud.base.begin();
    answer_author(&mut tx, answer, &operator.by(&cloud))
        .await
        .map_err(|error| runtime_failure(error.into()))?;
    tx.commit().await?;
    Ok(Redirect::back())
}
