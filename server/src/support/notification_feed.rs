use acloud_api::{NotificationFeed, NotificationItem};
use acloud_base::Error;
use acloud_base::notices::{Which, mark_read as mark, muted, received, unread};
use acloud_core::Cloud;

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

async fn pushed_items(
    cloud: &Cloud,
    user_id: i64,
    language: &str,
) -> laravel::Result<Vec<NotificationItem>> {
    let mut c = cloud.base.connection().await.map_err(failed)?;
    let notices = received(&mut c, user_id, PER_SOURCE, Some(language))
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

pub async fn feed(
    cloud: &Cloud,
    user_id: i64,
    language: &str,
) -> laravel::Result<NotificationFeed> {
    let muted = async { muted(&mut *cloud.base.connection().await?, user_id).await }
        .await
        .map_err(failed)?;
    let count_all = muted.is_empty();
    let (account, pushed, account_unread, suite_unread) = tokio::try_join!(
        account_items(cloud, user_id),
        pushed_items(cloud, user_id, language),
        async {
            if count_all {
                cloud.identity.notices.unread(user_id).await.map_err(failed)
            } else {
                Ok(0)
            }
        },
        async {
            if count_all {
                let mut c = cloud.base.connection().await.map_err(failed)?;
                unread(&mut c, user_id).await.map_err(failed)
            } else {
                Ok(0)
            }
        },
    )?;
    let mut items = account;
    items.extend(pushed.into_iter().filter(|item| !muted.contains(&item.app)));
    let unread = if count_all {
        account_unread + suite_unread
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
            "suite" => mark_suite(cloud, user_id, Which::One(number)).await,
            _ => Err(Error::invalid("id", "unknown notification")),
        };
    }
    let everything = app.is_none();
    if everything || app == Some("account") {
        cloud.identity.notices.mark_all_read(user_id).await?;
    }
    mark_suite(cloud, user_id, app.map_or(Which::All, Which::App)).await
}

async fn mark_suite(cloud: &Cloud, user_id: i64, which: Which<'_>) -> Result<(), Error> {
    let mut tx = cloud.base.begin();
    mark(&mut tx, user_id, which).await?;
    tx.commit().await
}
