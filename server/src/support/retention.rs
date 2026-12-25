use acloud_base::{Result, days, settings};
use acloud_core::Cloud;

pub const DELETED_ACCOUNTS_KEY: &str = "retention.deleted_accounts_days";
pub const DEFAULT_DELETED_ACCOUNT_DAYS: i64 = 30;

pub async fn deleted_account_days(cloud: &Cloud) -> Result<i64> {
    let mut c = cloud.base.connection().await?;
    let stored = settings(&mut c, &[DELETED_ACCOUNTS_KEY]).await?;
    let text = stored.get(DELETED_ACCOUNTS_KEY).map(String::as_str);
    Ok(days(text, DEFAULT_DELETED_ACCOUNT_DAYS))
}
