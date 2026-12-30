#![expect(clippy::expect_used)]

use acloud_base::rights::{Settlement, settle_newest};
use acloud_core::iam::By;
use acloud_core::users::NewUser;
use acloud_core::{Cloud, CloudConfig};
use acloud_rights::zones::ExposurePolicy;
use app::support::Account;
use laravel::Application;
use laravel::testing::TestResponse;

pub const PASSWORD: &str = "correct horse battery";
const HOME_PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);

pub const VISIT: &str = "text/html, application/xhtml+xml";

pub fn app() -> Application {
    app_with_envs([])
}

pub fn app_with_envs<const N: usize>(envs: [(&str, &str); N]) -> Application {
    app::testing::configure()
        .with_envs(envs)
        .with_services(|services| {
            services.singleton(async |app| {
                isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

pub async fn empty_database(base: &str) -> laravel::Result<String> {
    Ok(acloud_core::testing::empty_database(base).await?)
}

pub async fn isolated_cloud(config: &app::config::CloudConfig) -> laravel::Result<Cloud> {
    let url = empty_database(&config.database_url).await?;
    let mut cloud = app::services::open(CloudConfig {
        database_url: url,
        data: config.data_dir.clone(),
        max_connections: config.db_max_connections,
        app_key: laravel::str::random(16),
    })
    .await?;
    cloud.home = cloud.home.with_patience(HOME_PATIENCE);

    Ok(cloud)
}

pub async fn save_policies(cloud: &Cloud, policies: &[ExposurePolicy]) {
    let saved = cloud.access.save_policies(&By::System("test"), policies);
    saved.await.expect("policies");
    let settled = settle_newest(&cloud.db).await.expect("settled");
    assert_eq!(settled, Settlement::Confirmed);
}

pub async fn member(app: &Application, username: &str, is_admin: bool) -> Account {
    let cloud = app.resolve::<Cloud>().await;
    let user = cloud
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: username.to_owned(),
                display_name: username.to_owned(),
                email: None,
                password: PASSWORD.to_owned(),
                is_admin,
                quota_bytes: None,
            },
        )
        .await
        .expect("create the user");

    Account::from(
        cloud
            .users
            .credentials(user.id)
            .await
            .expect("load credentials"),
    )
}

pub async fn as_stored(app: &Application, account: &Account) -> Account {
    let cloud = app.resolve::<Cloud>().await;
    let stored = cloud.users.credentials(account.user.id).await;
    stored.expect("the account").into()
}

pub fn session_of(response: &TestResponse) -> String {
    response.cookie("acloud_session").expect("a session")
}

pub fn basic(login: &str, secret: &str) -> String {
    use base64::Engine;

    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{login}:{secret}"))
    )
}

pub async fn app_password(app: &Application, account: &Account) -> String {
    let cloud = app.resolve::<Cloud>().await;
    let (_, secret) = cloud
        .tokens
        .issue(account.user.id, "test client")
        .await
        .expect("issue a token");

    secret
}

pub fn confirmed() -> serde_json::Value {
    serde_json::json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } })
}
