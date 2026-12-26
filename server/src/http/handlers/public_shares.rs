use acloud_api::PublicShare;
use acloud_base::{Ctx, Error, only};
use acloud_core::Cloud;
use acloud_files::shares::{SharedWith, link, unlock_link};
use acloud_files::{Which, find};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::{Failure, Result};
use crate::support::listing::Listing;
use crate::support::{folder_view::folder_view, views};

const UNLOCKED: &str = "unlocked_shares";

#[laravel::input]
#[validate(anyone)]
pub struct Unlock {
    #[validate(required.message("required"))]
    password: Password,
}

pub struct Opened {
    pub id: i64,
    pub is_open: bool,
}

pub async fn opened(cloud: &Cloud, session: &Session, token: &str) -> acloud_base::Result<Opened> {
    let mut c = cloud.base.connection().await?;
    let share = link(&mut c, &cloud.iam, token).await?;
    let has_password = matches!(
        share.with,
        SharedWith::Link {
            has_password: true,
            ..
        }
    );
    let unlocked = session.get::<Vec<String>>(UNLOCKED).unwrap_or_default();

    Ok(Opened {
        id: share.id,
        is_open: !has_password || unlocked.iter().any(|known| known == token),
    })
}

async fn page(cloud: &Cloud, link: i64, folder: Option<i64>, listing: &Listing) -> Result<Page> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::link(link, &cloud.iam);
    let top = only(find(&mut c, &ctx, Which::Path(&[])).await?)?;
    drop(c);
    let shown = folder.or_else(|| top.node.is_dir.then_some(top.node.id));
    let view = match shown {
        Some(id) => Some(folder_view(cloud, &ctx, id, listing).await?),
        None => None,
    };
    let share = PublicShare {
        needs_password: false,
        entry: Some(views::file_entry(&top)),
    };

    Ok(inertia::render("public/Share", props! { share, view }))
}

pub async fn show(
    Params(token): Params<String>,
    Query(listing): Query<Listing>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let opened = opened(&cloud, &session, &token).await?;
    if !opened.is_open {
        let share = PublicShare {
            needs_password: true,
            entry: None,
        };
        return Ok(inertia::render(
            "public/Share",
            props! { share, view => serde_json::Value::Null },
        ));
    }

    page(&cloud, opened.id, None, &listing).await
}

pub async fn folder(
    Params((token, id)): Params<(String, i64)>,
    Query(listing): Query<Listing>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let opened = opened(&cloud, &session, &token).await?;
    if !opened.is_open {
        return Err(Error::Forbidden.into());
    }

    page(&cloud, opened.id, Some(id), &listing).await
}

pub async fn unlock(
    Params(token): Params<String>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Unlock>,
) -> Result<Redirect> {
    let client = input.request().ip().to_string();
    match unlock_link(
        &cloud.base,
        &cloud.iam,
        &token,
        input.password.as_str(),
        &client,
    )
    .await
    {
        Ok(_) => {}
        Err(Error::Unauthorized) => {
            return Err(Failure::invalid("password", "password_incorrect"));
        }
        Err(Error::Throttled) => {
            return Err(Failure::invalid("password", "password_throttled"));
        }
        Err(error) => return Err(error.into()),
    }
    let mut unlocked = session.get::<Vec<String>>(UNLOCKED).unwrap_or_default();
    if !unlocked.contains(&token) {
        unlocked.push(token.clone());
    }
    session.put(UNLOCKED, unlocked);

    Ok(Redirect::to(format!("/s/{token}")))
}
