use acloud_api::{ConnectedAppView, SessionView};
use acloud_core::Cloud;
use laravel::auth::Auth;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::identity::known_browser;
use crate::identity::login::{Arrival, DEVICE_KEY};
use crate::support::Account;
use crate::support::props::lazy_page;

async fn current(cloud: &Cloud, user_id: i64, session: &Session) -> Option<i64> {
    let token = session.get::<String>(DEVICE_KEY)?;

    cloud
        .identity
        .sessions
        .touch(user_id, &token)
        .await
        .ok()
        .flatten()
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/Sessions",
        lazy_page(
            &["sessions", "apps"],
            sessions_data(Cloud::clone(&cloud), account.user.id, session),
        ),
    ))
}

async fn sessions_data(cloud: Cloud, user_id: i64, session: Session) -> Result<Value> {
    let here = current(&cloud, user_id, &session).await;
    let sessions: Vec<SessionView> = cloud
        .identity
        .sessions
        .list(user_id)
        .await?
        .into_iter()
        .map(|item| SessionView {
            id: item.id,
            device: item.user_agent,
            ip: item.ip,
            method: item.method,
            created_at: item.created_at,
            last_seen_at: item.last_seen_at,
            is_current: Some(item.id) == here,
        })
        .collect();
    let apps: Vec<ConnectedAppView> = cloud
        .identity
        .sessions
        .apps(user_id)
        .await?
        .into_iter()
        .map(|app| ConnectedAppView {
            id: app.id,
            name: app.name,
            created_at: app.created_at,
            last_used_at: app.last_used_at,
            last_ip: app.last_ip,
        })
        .collect();

    Ok(json!({ "sessions": sessions, "apps": apps }))
}

pub async fn destroy(
    auth: Auth<Account>,
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    let here = current(&cloud, account.user.id, &session).await;
    cloud.identity.sessions.end(account.user.id, id).await?;
    if here == Some(id) {
        auth.logout().await?;
        return Ok(Redirect::to("/login"));
    }

    Ok(Redirect::back())
}

pub async fn destroy_others(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Redirect> {
    let here = current(&cloud, account.user.id, &session).await;
    cloud
        .identity
        .sessions
        .end_others(account.user.id, here)
        .await?;
    known_browser::know(&session, &cloud, &Arrival::of(&request), account.user.id).await?;

    Ok(Redirect::back())
}

pub async fn destroy_apps(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud
        .identity
        .sessions
        .end_all_apps(account.user.id)
        .await?;

    Ok(Redirect::back())
}
