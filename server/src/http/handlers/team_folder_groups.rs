use acloud_core::Cloud;
use acloud_files::Permissions;
use acloud_files::teams::Change;
use laravel::prelude::*;

use crate::http::{Failure, Result};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct GroupRole {
    #[validate(required)]
    group_id: i64,
    #[validate(required)]
    role: String,
}

pub async fn update(
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<GroupRole>,
) -> Result<Redirect> {
    let permissions = match input.role.as_str() {
        "viewer" => Permissions::READ,
        "editor" => Permissions::EDITOR,
        "manager" => Permissions::ALL,
        _ => return Err(Failure::invalid("role", "use viewer, editor or manager")),
    };
    let change = Change::Group(input.group_id, Some(permissions));
    cloud.teams.change(id, change).await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Params((id, group)): Params<(i64, i64)>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud.teams.change(id, Change::Group(group, None)).await?;

    Ok(Redirect::back())
}
