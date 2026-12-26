use acloud_api::{FolderView, PublicShare};
use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::files::paging::PageQuery;
use acloud_core::files::{Entry, window_of_entries};
use acloud_core::shares::Grantee;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::http::{Failure, Result};
use crate::support::listing::Listing;
use crate::support::{public_tree, views};

const UNLOCKED: &str = "unlocked_shares";

#[laravel::input]
#[validate(anyone)]
pub struct Unlock {
    #[validate(required.message("required"))]
    password: Password,
}

pub async fn is_open(cloud: &Cloud, session: &Session, token: &str) -> acloud_base::Result<bool> {
    let share = cloud.shares.open_link(token).await?;
    let has_password = matches!(
        share.grantee,
        Grantee::Link {
            has_password: true,
            ..
        }
    );
    let unlocked = session.get::<Vec<String>>(UNLOCKED).unwrap_or_default();

    Ok(!has_password || unlocked.iter().any(|known| known == token))
}

pub async fn show(
    Params(token): Params<String>,
    Query(listing): Query<Listing>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    if !is_open(&cloud, &session, &token).await? {
        let share = PublicShare {
            needs_password: true,
            entry: None,
        };
        return Ok(inertia::render(
            "public/Share",
            props! { share, view => serde_json::Value::Null },
        ));
    }
    let root = cloud.shares.link_entry(&token, &[]).await?;
    let view = if root.node.is_dir {
        Some(folder_view(&cloud, &token, root.node.id, &listing.page()).await?)
    } else {
        None
    };
    let share = PublicShare {
        needs_password: false,
        entry: Some(views::file_entry(&root)),
    };

    Ok(inertia::render("public/Share", props! { share, view }))
}

pub async fn folder(
    Params((token, id)): Params<(String, i64)>,
    Query(listing): Query<Listing>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    if !is_open(&cloud, &session, &token).await? {
        return Err(Error::Forbidden.into());
    }
    let root = cloud.shares.link_entry(&token, &[]).await?;
    let view = folder_view(&cloud, &token, id, &listing.page()).await?;
    let share = PublicShare {
        needs_password: false,
        entry: Some(views::file_entry(&root)),
    };

    Ok(inertia::render("public/Share", props! { share, view }))
}

pub async fn unlock(
    Params(token): Params<String>,
    session: Session,
    cloud: Inject<Cloud>,
    input: ValidRequest<Unlock>,
) -> Result<Redirect> {
    let client = input.request().ip().to_string();
    match cloud
        .shares
        .verify_link_password(&token, input.password.as_str(), &client)
        .await
    {
        Ok(()) => {}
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

async fn folder_view(
    cloud: &Cloud,
    token: &str,
    id: i64,
    query: &PageQuery,
) -> acloud_base::Result<FolderView> {
    let found = public_tree::find(cloud, token, id).await?;
    if !found.entry.node.is_dir {
        return Err(Error::NotFound);
    }
    let entries: Vec<Entry> = cloud.shares.link_children(token, id).await?;
    let window = window_of_entries(entries, query)?;

    Ok(FolderView {
        folder: views::file_entry(&found.entry),
        crumbs: found
            .crumbs
            .into_iter()
            .map(|crumb| acloud_api::Crumb {
                id: crumb.id,
                name: crumb.name,
            })
            .collect(),
        entries: views::file_entries(&window.entries),
        total: window.total,
        folders: window.folders,
        next: window.next,
    })
}
