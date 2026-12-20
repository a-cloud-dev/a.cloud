use acloud_core::Cloud;
use acloud_core::home::Reader;
use acloud_matrix::Matrix;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, home_views, places, suite};

const ISSUES: usize = 6;

#[laravel::query]
pub struct Zone {
    tz: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct StartPage {
    #[validate(required.message("required"))]
    page: String,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Query(zone): Query<Zone>,
    cloud: Inject<Cloud>,
    matrix: Inject<Matrix>,
) -> Result<Page> {
    let user = &account.user;
    let stored = cloud.profiles.time_zone(user.id).await.unwrap_or_default();
    let time_zone = if stored.is_empty() {
        zone.tz.as_deref()
    } else {
        Some(stored.as_str())
    };
    let suite_apps = cloud.instance.suite_app_states().await?;
    let (parts, work) = tokio::join!(
        cloud.home.read(Reader {
            id: user.id,
            is_admin: user.is_admin,
            time_zone,
        }),
        async {
            if suite_apps.get("projects") == Some(&true) {
                cloud.projects.work(user.id).await.ok()
            } else {
                None
            }
        },
    );
    let mut home = home_views::home(parts, user.start_page.clone());
    if suite_apps.get("wiki") != Some(&true) {
        home.wiki = None;
    }
    if let Some(recent) = home.recent.as_mut() {
        places::fill(&cloud, user.id, recent).await;
    }

    home.issues = work
        .map(|work| {
            work.assigned
                .into_iter()
                .take(ISSUES)
                .map(home_views::issue)
                .collect()
        })
        .unwrap_or_default();

    let user_id = user.id;
    let mail_cloud = cloud.clone();
    let mail = inertia::defer(
        async move || -> laravel::Result<Option<acloud_api::HomeMail>> {
            Ok(suite::home_mail(&mail_cloud, user_id).await)
        },
    );
    let chat_matrix = matrix.clone();
    let chat = inertia::defer(
        async move || -> laravel::Result<Option<acloud_api::HomeChat>> {
            Ok(suite::home_chat(&chat_matrix, user_id).await)
        },
    );

    Ok(inertia::render(
        "home/Home",
        props! { home, mail => mail, chat => chat },
    ))
}

pub async fn companion(
    Authenticated(account): Authenticated<Account>,
    Query(zone): Query<Zone>,
    cloud: Inject<Cloud>,
) -> Result<Json<acloud_api::CompanionView>> {
    let user = &account.user;
    let stored = cloud.profiles.time_zone(user.id).await.unwrap_or_default();
    let time_zone = if stored.is_empty() {
        zone.tz.as_deref()
    } else {
        Some(stored.as_str())
    };
    let (events, assigned) = tokio::join!(
        cloud.home.today_events(Reader {
            id: user.id,
            is_admin: user.is_admin,
            time_zone,
        }),
        async {
            if cloud
                .instance
                .suite_app_enabled("projects")
                .await
                .unwrap_or(false)
            {
                cloud.projects.assigned_issues(user.id, ISSUES as i64).await
            } else {
                Ok(Vec::new())
            }
        },
    );
    let events = events.ok().map(home_views::events);
    let issues = assigned
        .map(|items| items.into_iter().map(home_views::issue).collect())
        .unwrap_or_default();
    Ok(Json(acloud_api::CompanionView { events, issues }))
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
