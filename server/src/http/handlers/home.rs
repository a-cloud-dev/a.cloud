use acloud_core::Cloud;
use acloud_core::home::Reader;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, home_views, places};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct StartPage {
    #[validate(required.message("required"))]
    page: String,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    let user = &account.user;
    let parts = cloud
        .home
        .read(Reader {
            id: user.id,
            is_admin: user.is_admin,
        })
        .await;
    let mut home = home_views::home(parts, user.start_page.clone());
    if let Some(recent) = home.recent.as_mut() {
        places::fill(&cloud, user.id, recent).await;
    }

    Ok(inertia::render("home/Home", props! { home }))
}

#[laravel::auth::page(home)]
pub async fn landing(Authenticated(account): Authenticated<Account>) -> Result<Redirect> {
    Ok(Redirect::to(if account.user.start_page == "files" {
        "/files"
    } else {
        "/home"
    }))
}

pub async fn choose(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<StartPage>,
) -> Result<Redirect> {
    cloud
        .home
        .set_start_page(account.user.id, &input.page)
        .await?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    #[validate(required.message("required"))]
    theme: String,
}

pub async fn choose_theme(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<Theme>,
) -> Result<Redirect> {
    cloud.home.set_theme(account.user.id, &input.theme).await?;

    Ok(Redirect::back())
}
