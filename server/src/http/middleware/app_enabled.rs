use acloud_core::{Cloud, instance::SUITE_APPS};
use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};

use crate::support::Account;

const APPS: [(&str, &str); 11] = [
    ("calendar", "/calendar"),
    ("chat", "/chat"),
    ("contacts", "/contacts"),
    ("mail", "/mail"),
    ("meet", "/meet"),
    ("projects", "/projects"),
    ("wiki", "/wiki"),
    ("projects", "/apps/projects"),
    ("wiki", "/apps/wiki"),
    ("projects", "/plugins/projects"),
    ("wiki", "/plugins/wiki"),
];

fn app_of(path: &str) -> Option<&'static str> {
    APPS.iter()
        .find(|(_, prefix)| {
            path.strip_prefix(*prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .map(|(app, _)| *app)
}

#[middleware]
pub async fn ensure_app_enabled(
    auth: Auth<Account>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let Some(app) = app_of(request.path()) else {
        return Ok(next.run(request).await);
    };
    if SUITE_APPS.contains(&app) {
        let cloud = laravel::resolve::<Cloud>().await?;
        let enabled = cloud
            .instance
            .suite_app_enabled(app)
            .await
            .map_err(|error| laravel::Error::new(500, error))?;
        laravel::abort_if(!enabled, 404)?;
        return Ok(next.run(request).await);
    }
    let is_admin = auth
        .user()
        .await?
        .is_some_and(|account| account.user.is_admin);
    if !is_admin {
        let cloud = laravel::resolve::<Cloud>().await?;
        let settings = cloud
            .instance
            .read()
            .await
            .map_err(|error| laravel::Error::new(500, error))?;
        laravel::abort_if(settings.disabled_apps.iter().any(|off| off == app), 404)?;
    }

    Ok(next.run(request).await)
}
