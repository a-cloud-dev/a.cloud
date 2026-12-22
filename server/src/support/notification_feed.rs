use std::collections::BTreeMap;

use acloud_api::{NotificationFeed, NotificationItem};
use acloud_core::{Cloud, Error};

const PER_SOURCE: i64 = 10;
const SHOWN: usize = 20;

fn failed(error: Error) -> laravel::Error {
    laravel::Error::new(500, error)
}

async fn account_items(cloud: &Cloud, user_id: i64) -> laravel::Result<Vec<NotificationItem>> {
    let notices = cloud
        .identity
        .notices
        .list(user_id, PER_SOURCE)
        .await
        .map_err(failed)?;
    Ok(notices
        .into_iter()
        .map(|notice| NotificationItem {
            id: format!("account-{}", notice.id),
            app: "account".to_owned(),
            title: notice.kind.replace('_', " "),
            href: Some("/account/security".to_owned()),
            kind: notice.kind,
            details: serde_json::from_str(&notice.message).unwrap_or_default(),
            at: notice.created_at,
            read: notice.read_at.is_some(),
        })
        .collect())
}

async fn project_items(cloud: &Cloud, user_id: i64) -> laravel::Result<Vec<NotificationItem>> {
    let notices = cloud.projects.notices(user_id).await.map_err(failed)?;
    Ok(notices
        .into_iter()
        .take(usize::try_from(PER_SOURCE).unwrap_or(10))
        .map(|notice| NotificationItem {
            id: format!("project-{}", notice.id),
            app: "projects".to_owned(),
            title: format!("{}: {}", notice.issue_key, notice.issue_summary),
            href: Some("/projects/notifications".to_owned()),
            kind: notice.kind,
            details: BTreeMap::from([
                ("key".to_owned(), notice.issue_key),
                ("summary".to_owned(), notice.issue_summary),
                ("actor".to_owned(), notice.actor_name.unwrap_or_default()),
            ]),
            at: notice.created_at,
            read: notice.read,
        })
        .collect())
}

async fn pushed_items(cloud: &Cloud, user_id: i64) -> laravel::Result<Vec<NotificationItem>> {
    let notices = cloud
        .notifications
        .list(user_id, PER_SOURCE)
        .await
        .map_err(failed)?;
    Ok(notices
        .into_iter()
        .map(|notice| NotificationItem {
            id: format!("suite-{}", notice.id),
            app: notice.app,
            kind: notice.kind,
            title: notice.title,
            href: notice.href,
            details: notice.details.0,
            at: notice.created_at,
            read: notice.read_at.is_some(),
        })
        .collect())
}

pub async fn feed(cloud: &Cloud, user_id: i64) -> laravel::Result<NotificationFeed> {
    let muted = cloud
        .notifications
        .silenced_apps(user_id)
        .await
        .map_err(failed)?;
    let projects_enabled = !muted.iter().any(|app| app == "projects");
    let count_all = muted.is_empty();
    let (account, project, pushed, account_unread, project_unread, suite_unread) = tokio::try_join!(
        account_items(cloud, user_id),
        async {
            if projects_enabled {
                project_items(cloud, user_id).await
            } else {
                Ok(Vec::new())
            }
        },
        pushed_items(cloud, user_id),
        async {
            if count_all {
                cloud.identity.notices.unread(user_id).await.map_err(failed)
            } else {
                Ok(0)
            }
        },
        async {
            if count_all {
                cloud.projects.unread(user_id).await.map_err(failed)
            } else {
                Ok(0)
            }
        },
        async {
            if count_all {
                cloud.notifications.unread(user_id).await.map_err(failed)
            } else {
                Ok(0)
            }
        },
    )?;
    let mut items = account;
    items.extend(project);
    items.extend(pushed.into_iter().filter(|item| !muted.contains(&item.app)));
    let unread = if count_all {
        account_unread + project_unread + suite_unread
    } else {
        i64::try_from(items.iter().filter(|item| !item.read).count()).unwrap_or(0)
    };
    items.sort_by_key(|item| std::cmp::Reverse(item.at));
    items.truncate(SHOWN);

    Ok(NotificationFeed { unread, items })
}

pub async fn mark_read(
    cloud: &Cloud,
    user_id: i64,
    id: Option<&str>,
    app: Option<&str>,
) -> Result<(), Error> {
    if let Some(id) = id {
        let (source, number) = id
            .split_once('-')
            .ok_or_else(|| Error::invalid("id", "unknown notification"))?;
        let number: i64 = number
            .parse()
            .map_err(|_| Error::invalid("id", "unknown notification"))?;
        return match source {
            "account" => cloud.identity.notices.mark_read(user_id, number).await,
            "project" => cloud.projects.read_notices(user_id, Some(number)).await,
            "suite" => {
                cloud
                    .notifications
                    .mark_read(user_id, Some(number), None)
                    .await
            }
            _ => Err(Error::invalid("id", "unknown notification")),
        };
    }
    let everything = app.is_none();
    if everything || app == Some("account") {
        cloud.identity.notices.mark_all_read(user_id).await?;
    }
    if everything || app == Some("projects") {
        cloud.projects.read_notices(user_id, None).await?;
    }
    cloud.notifications.mark_read(user_id, None, app).await
}
