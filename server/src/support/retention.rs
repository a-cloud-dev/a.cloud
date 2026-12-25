use acloud_core::Cloud;

pub const DELETED_ACCOUNTS_KEY: &str = "retention.deleted_accounts_days";
pub const DEFAULT_DELETED_ACCOUNT_DAYS: i64 = 30;

pub async fn deleted_account_days(cloud: &Cloud) -> acloud_base::Result<i64> {
    cloud
        .settings
        .get_days(DELETED_ACCOUNTS_KEY, DEFAULT_DELETED_ACCOUNT_DAYS)
        .await
}
