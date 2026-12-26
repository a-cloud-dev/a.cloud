use acloud_api::{AgendaEntry, HomeView};
use acloud_core::Cloud;
use acloud_core::home::Reader;
use acloud_core::profile::Day;
use acloud_rights::zones::{TargetKind, decide};
use acloud_runtime::Caller;
use axum::Extension;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::http::handlers::plugin_api::caller;
use crate::http::middleware::zone::ResolvedZone;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::{Account, home_views, places};

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct StartPage {
    #[validate(required.message("required"))]
    page: String,
}

#[laravel::query]
pub struct Place {
    tz: Option<String>,
}

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    Query(place): Query<Place>,
    Extension(zone): Extension<ResolvedZone>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
) -> Result<Page> {
    let reader = caller(&account, &zone);
    let person = account.user.id;
    let day_cloud = Cloud::clone(&cloud);
    let runtime = ComponentRuntime::clone(&runtime);
    let agenda = inertia::optional(async move || -> laravel::Result<Vec<AgendaEntry>> {
        let zone = place.tz.as_deref().unwrap_or_default();
        let day = day_cloud.profiles.today(person, zone).await?;
        Ok(agenda_of(&runtime, &reader, day).await)
    });
    let cloud = Cloud::clone(&cloud);
    let shows_files = decide(&zone.snapshot, &zone.trust, TargetKind::App, "files").is_allowed();
    let home = inertia::lazy(async move || home_of(&cloud, &account, shows_files).await);

    Ok(inertia::render(
        "home/Home",
        props! { home => home, agenda => agenda },
    ))
}

async fn agenda_of(runtime: &ComponentRuntime, reader: &Caller, day: Day) -> Vec<AgendaEntry> {
    let found = match runtime.flight().await {
        Ok(flight) => flight.agenda(reader, day).await,
        Err(stopped) => Err(stopped),
    };
    match found {
        Ok(items) => home_views::agenda(items, day),
        Err(error) => {
            tracing::warn!(%error, "no app was asked for the day");
            Vec::new()
        }
    }
}

async fn home_of(cloud: &Cloud, account: &Account, shows_files: bool) -> laravel::Result<HomeView> {
    let user = &account.user;
    let parts = cloud
        .home
        .read(Reader {
            id: user.id,
            is_admin: user.is_admin,
        })
        .await;
    let mut home = home_views::home(parts, user.start_page.clone());
    if !shows_files {
        home.recent = None;
    }
    if let Some(recent) = home.recent.as_mut() {
        places::fill(cloud, user.id, recent).await;
    }

    Ok(home)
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
