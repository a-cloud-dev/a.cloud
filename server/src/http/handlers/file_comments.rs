use acloud_api::FileComment;
use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_files::history::{self, Comment};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewComment {
    #[validate(required.message("required"), max_length(4000).message("max_length::max"))]
    body: String,
}

fn view(comment: Comment) -> FileComment {
    FileComment {
        id: comment.id,
        author_id: comment.author_id,
        author: comment.author,
        body: comment.body,
        created_at: comment.created_at,
        can_delete: comment.can_delete,
    }
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Json<Vec<FileComment>>> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let comments = history::comments(&mut c, &ctx, id).await?;

    Ok(Json(comments.into_iter().map(view).collect()))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewComment>,
) -> Result<Json<FileComment>> {
    let mut tx = cloud.base.begin();
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    let comment = history::comment(&mut tx, &ctx, id, &input.body).await?;
    tx.commit().await?;

    Ok(Json(view(comment)))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params((id, comment)): Params<(i64, i64)>,
    cloud: Inject<Cloud>,
) -> Result<Json<()>> {
    let mut tx = cloud.base.begin();
    let ctx = Ctx::person(account.user.id, &cloud.iam);
    history::delete_comment(&mut tx, &ctx, id, comment).await?;
    tx.commit().await?;

    Ok(Json(()))
}
