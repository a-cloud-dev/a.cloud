use acloud_core::users::NewUser;
use acloud_core::{Cloud, CloudConfig};
use app::support::Account;
use laravel::Application;

pub const PASSWORD: &str = "correct horse battery";

pub fn app() -> Application {
    app::testing::configure()
        .with_services(|services| {
            services.singleton(async |app| {
                isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

#[allow(
    dead_code,
    reason = "only suites covering Wiki or Projects need these fixtures"
)]
pub fn suite_app() -> Application {
    app::testing::configure()
        .with_services(|services| {
            services.singleton(async |app| {
                let cloud =
                    isolated_cloud(app.config().section::<app::config::CloudConfig>()).await?;
                for id in acloud_core::instance::SUITE_APPS {
                    cloud
                        .settings
                        .set(&format!("suite.app.{id}"), "true")
                        .await?;
                }
                Ok(cloud)
            });
        })
        .create()
}

pub async fn empty_database(base: &str) -> laravel::Result<String> {
    Ok(acloud_core::testing::empty_database(base).await?)
}

pub async fn isolated_cloud(config: &app::config::CloudConfig) -> laravel::Result<Cloud> {
    let url = empty_database(&config.database_url).await?;
    let cloud = app::services::open(CloudConfig {
        database_url: url,
        data: config.data_dir.clone(),
        max_connections: 4,
    })
    .await?;

    Ok(cloud)
}

pub async fn member(app: &Application, username: &str, is_admin: bool) -> Account {
    let cloud = app.resolve::<Cloud>().await;
    let user = cloud
        .users
        .create(NewUser {
            username: username.to_owned(),
            display_name: username.to_owned(),
            email: None,
            password: PASSWORD.to_owned(),
            is_admin,
            quota_bytes: None,
        })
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
