use acloud_core::Cloud;
use laravel::Application;
use laravel::testing::prelude::*;
use reqwest::redirect::Policy;
use serde_json::{Value, json};

pub const KEYCLOAK: &str = "http://localhost:18180";
pub const ISSUER: &str = "http://localhost:18180/realms/acloud";
pub const PORT: u16 = 18765;
pub const APP_URL: &str = "http://localhost:18765";

pub fn app() -> Application {
    let cloud_config = |services: &mut laravel::container::Registrar| {
        services.singleton(async |app| {
            crate::support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
        });
    };
    app::testing::configure()
        .with_envs([
            ("APP_URL", APP_URL),
            ("OIDC_ALLOW_PRIVATE_NETWORKS", "true"),
        ])
        .with_services(cloud_config)
        .create()
}

pub struct Browser {
    client: reqwest::Client,
}

impl Browser {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .cookie_store(true)
            .redirect(Policy::none())
            .build()
            .expect("client");
        Self { client }
    }

    pub async fn signs_in(&self, authorize_url: &str, username: &str) -> Landing {
        let page = self
            .client
            .get(authorize_url)
            .send()
            .await
            .expect("authorize");
        if page.status().is_redirection() {
            return Landing::Redirect(location(&page));
        }
        let html = page.text().await.expect("login page");
        let action = form_action(&html).expect("a login form");
        let answer = self
            .client
            .post(action)
            .form(&[
                ("username", username),
                ("password", &format!("{username}-Pass-12345")),
                ("credentialId", ""),
            ])
            .send()
            .await
            .expect("login");
        if answer.status().is_redirection() {
            return Landing::Redirect(location(&answer));
        }
        Landing::Page
    }

    pub async fn get(&self, url: &str) -> (u16, Option<String>) {
        let response = self.client.get(url).send().await.expect("get");
        let status = response.status().as_u16();
        let target = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        (status, target)
    }
}

pub enum Landing {
    Redirect(String),
    Page,
}

impl Landing {
    pub fn redirect(self) -> String {
        let Self::Redirect(url) = self else {
            return String::new();
        };
        url
    }
}

fn location(response: &reqwest::Response) -> String {
    response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .expect("a location header")
        .to_owned()
}

fn form_action(html: &str) -> Option<String> {
    let start = html.find("id=\"kc-form-login\"")?;
    let from = &html[..start];
    let open = from.rfind("<form")?;
    let tag = &html[open..html[open..].find('>')? + open];
    let action = tag.split("action=\"").nth(1)?.split('"').next()?;
    Some(action.replace("&amp;", "&"))
}

pub fn path_of(url: &str) -> String {
    let parsed = url::Url::parse(url).expect("url");
    match parsed.query() {
        Some(query) => format!("{}?{query}", parsed.path()),
        None => parsed.path().to_owned(),
    }
}

pub async fn admin_token() -> String {
    let answer: Value = reqwest::Client::new()
        .post(format!(
            "{KEYCLOAK}/realms/master/protocol/openid-connect/token"
        ))
        .form(&[
            ("grant_type", "password"),
            ("client_id", "admin-cli"),
            ("username", "admin"),
            ("password", "admin"),
        ])
        .send()
        .await
        .expect("admin token")
        .json()
        .await
        .expect("json");
    answer["access_token"].as_str().expect("token").to_owned()
}

pub async fn admin_get(path: &str) -> Value {
    reqwest::Client::new()
        .get(format!("{KEYCLOAK}/admin/realms/acloud{path}"))
        .bearer_auth(admin_token().await)
        .send()
        .await
        .expect("admin get")
        .json()
        .await
        .expect("json")
}

pub async fn admin_send(method: reqwest::Method, path: &str) -> u16 {
    reqwest::Client::new()
        .request(method, format!("{KEYCLOAK}/admin/realms/acloud{path}"))
        .bearer_auth(admin_token().await)
        .send()
        .await
        .expect("admin call")
        .status()
        .as_u16()
}

pub async fn kc_user_id(username: &str) -> String {
    let found = admin_get(&format!("/users?username={username}&exact=true")).await;
    found[0]["id"].as_str().expect("user id").to_owned()
}

pub async fn kc_group_id(name: &str) -> String {
    let found = admin_get(&format!("/groups?search={name}")).await;
    found[0]["id"].as_str().expect("group id").to_owned()
}

pub fn provider_body(overrides: Value) -> Value {
    let mut body = json!({
        "slug": "keycloak",
        "label": "Keycloak",
        "issuer": ISSUER,
        "clientId": "acloud",
        "clientSecret": "acloud-secret",
        "clearSecret": false,
        "scopes": "openid profile email",
        "isEnabled": true,
        "autoCreate": true,
        "linkByVerifiedEmail": false,
        "allowedDomains": [],
        "allowedGroups": [],
        "claimUsername": "preferred_username",
        "claimDisplayName": "name",
        "claimEmail": "email",
        "claimQuota": "quota",
        "claimGroups": "groups",
        "claimAdmin": "groups",
        "adminValues": ["admins"],
        "syncGroups": true,
    });
    if let (Some(target), Some(extra)) = (body.as_object_mut(), overrides.as_object()) {
        for (key, value) in extra {
            target.insert(key.clone(), value.clone());
        }
    }
    body
}

pub async fn add_provider(app: &Application, overrides: Value) {
    let admin = crate::support::member(app, "root", true).await;
    app.post("/admin/sso/providers")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/sso")
        .json(provider_body(overrides))
        .await
        .assert_redirect();
}

pub async fn cloud(app: &Application) -> laravel::prelude::Inject<Cloud> {
    app.resolve::<Cloud>().await
}

pub async fn groups_of(cloud: &Cloud, username: &str) -> Vec<String> {
    let mut found = Vec::new();
    for group in acloud_core::testing::groups::list(cloud)
        .await
        .expect("groups")
    {
        let members = acloud_core::testing::groups::members(cloud, group.id)
            .await
            .expect("members");
        if members.iter().any(|member| member.username == username) {
            found.push(group.name);
        }
    }
    found.sort();
    found
}

pub async fn set_email(cloud: &Cloud, id: i64, email: &str) {
    let user = cloud.users.find(id).await.expect("user");
    let update = acloud_core::users::UserUpdate {
        display_name: user.display_name,
        email: Some(email.to_owned()),
        is_admin: user.is_admin,
        is_disabled: false,
        quota_bytes: None,
    };
    cloud
        .users
        .update(&acloud_core::iam::By::System("test"), id, &update)
        .await
        .expect("email");
}

pub async fn authorize_url(
    app: &Application,
    jar: &laravel::testing::TestResponse,
) -> (laravel::testing::TestResponse, String) {
    let start = app
        .get("/auth/sso/keycloak/redirect")
        .with_cookies_from(jar)
        .await;
    let url = start.header("location").expect("authorize url").to_owned();
    (start, url)
}

pub async fn sso_login(
    app: &Application,
    jar: &laravel::testing::TestResponse,
    username: &str,
) -> laravel::testing::TestResponse {
    let (start, authorize) = authorize_url(app, jar).await;
    let callback = Browser::new()
        .signs_in(&authorize, username)
        .await
        .redirect();

    app.get(path_of(&callback)).with_cookies_from(&start).await
}

pub async fn fresh_login(app: &Application, username: &str) -> laravel::testing::TestResponse {
    sso_login(app, &app.get("/login").await, username).await
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_secs()
}
