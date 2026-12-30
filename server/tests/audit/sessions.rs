use acloud_base::Ask;
use acloud_base::audit::Filter;
use acloud_base::audit::search;
use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;
use app::support::Account;

pub async fn sign_in(app: &Application, agent: &str) -> TestResponse {
    let response = app
        .post("/login")
        .header("user-agent", agent)
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();

    response
}

pub async fn alive(app: &Application, session: &TestResponse) -> bool {
    app.get("/files")
        .with_cookies_from(session)
        .await
        .header("location")
        .is_none()
}

async fn session_ids(app: &Application, session: &TestResponse) -> (Vec<i64>, Option<i64>) {
    let page = app
        .get("/account/sessions")
        .with_cookies_from(session)
        .await;
    let body = page.assert_inertia().page().props["sessions"].clone();
    let list = body.as_array().cloned().unwrap_or_default();
    let ids = list.iter().filter_map(|item| item["id"].as_i64()).collect();
    let current = list
        .iter()
        .find(|item| item["isCurrent"] == true)
        .and_then(|item| item["id"].as_i64());

    (ids, current)
}

async fn end_sessions(app: &Application, by: &TestResponse, path: &str) {
    app.delete(path)
        .with_cookies_from(by)
        .from("/account/sessions")
        .await
        .assert_redirect_back();
}

#[laravel::test(app = support::app)]
async fn people_see_their_sessions_and_end_one_of_them(app: Application) {
    support::member(&app, "alice", false).await;
    let laptop = sign_in(&app, "Firefox on laptop").await;
    let phone = sign_in(&app, "Safari on phone").await;
    sign_in(&app, "Chrome on tablet").await;

    let (ids, current) = session_ids(&app, &laptop).await;
    assert_eq!(ids.len(), 3);
    assert!(current.is_some());
    let phone_id = session_ids(&app, &phone).await.1.expect("phone");

    end_sessions(&app, &laptop, &format!("/account/sessions/{phone_id}")).await;

    assert!(!alive(&app, &phone).await);
    assert!(alive(&app, &laptop).await);
}

#[laravel::test(app = support::app)]
async fn ending_all_other_sessions_keeps_only_the_current_one(app: Application) {
    support::member(&app, "alice", false).await;
    let laptop = sign_in(&app, "Firefox on laptop").await;
    let phone = sign_in(&app, "Safari on phone").await;
    let tablet = sign_in(&app, "Chrome on tablet").await;
    let here = session_ids(&app, &laptop).await.1.expect("current");

    end_sessions(&app, &laptop, "/account/sessions").await;

    assert!(!alive(&app, &phone).await);
    assert!(!alive(&app, &tablet).await);
    assert!(alive(&app, &laptop).await);
    assert_eq!(session_ids(&app, &laptop).await.0, vec![here]);
}

#[laravel::test(app = support::app)]
async fn a_new_device_leaves_a_notice_and_a_known_one_does_not(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    sign_in(&app, "Firefox on laptop").await;
    sign_in(&app, "Firefox on laptop").await;
    assert_eq!(
        cloud
            .identity
            .notices
            .unread(account.user.id)
            .await
            .expect("count"),
        0
    );

    let phone = sign_in(&app, "Safari on phone").await;

    let notices = cloud
        .identity
        .notices
        .list(account.user.id, 10)
        .await
        .expect("list");
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].kind, "new_device");
    let page = app.get("/account/security").with_cookies_from(&phone).await;
    let page = page.assert_inertia();
    page.has_count("security.notices", 1)
        .equals("security.notices.0.kind", "new_device")
        .equals("security.notices.0.details.userAgent", "Safari on phone")
        .has("security.notices.0.details.address");
    app.post("/account/notices/read")
        .with_cookies_from(&phone)
        .from("/account/security")
        .await
        .assert_redirect_back();
    assert_eq!(
        cloud
            .identity
            .notices
            .unread(account.user.id)
            .await
            .expect("count"),
        0
    );
}

#[laravel::test(app = support::app)]
async fn a_password_change_disabling_or_losing_admin_rights_ends_the_other_sessions(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    let account = support::member(&app, "alice", false).await;
    let here = sign_in(&app, "Firefox on laptop").await;
    let other = sign_in(&app, "Chrome on tablet").await;

    let changed = app
        .put("/account/password")
        .with_cookies_from(&here)
        .from("/account/security")
        .json(
            json!({ "currentPassword": support::PASSWORD, "newPassword": "a brand new password" }),
        )
        .await;
    changed.assert_redirect_back();
    assert!(!alive(&app, &other).await);
    assert!(alive(&app, &changed).await);

    app.put(format!("/admin/users/{}", account.user.id))
        .acting_as(&admin)
        .from("/admin/users")
        .json(json!({ "displayName": "Alice", "isDisabled": true, "isAdmin": false }))
        .await
        .assert_redirect_back();
    assert!(!alive(&app, &changed).await);
}

#[laravel::test(app = support::app)]
async fn connected_apps_show_where_they_were_last_used_and_all_can_be_ended(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &account).await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .tokens
        .authenticate("alice", &secret, "198.51.100.77")
        .await
        .expect("token");
    let here = sign_in(&app, "Firefox").await;

    let page = app.get("/account/sessions").with_cookies_from(&here).await;
    page.assert_inertia()
        .has_count("apps", 1)
        .equals("apps.0.lastIp", "198.51.100.77");
    app.delete("/account/apps")
        .with_cookies_from(&here)
        .from("/account/sessions")
        .await
        .assert_redirect_back();

    assert!(
        cloud
            .tokens
            .authenticate("alice", &secret, "198.51.100.77")
            .await
            .is_err()
    );
}

async fn ended_access(cloud: &Cloud) -> Vec<String> {
    let everything = Filter::default();
    let mut connection = cloud.base.connection().await.expect("connection");
    let events = search(&mut connection, &everything, &Ask::first(20)).await;
    events
        .expect("audit events")
        .items
        .into_iter()
        .filter_map(|event| event.details.get("endedAccess").cloned())
        .collect()
}

async fn a_reset_ends_app_passwords(app: &Application, admin: &Account, account: &Account) {
    let cloud = app.resolve::<Cloud>().await;
    let (_, again) = cloud
        .tokens
        .issue(account.user.id, "phone")
        .await
        .expect("an app password");
    app.put(format!("/admin/users/{}/password", account.user.id))
        .acting_as(admin)
        .with_session(support::confirmed())
        .from("/admin/users")
        .json(json!({ "password": "set by an administrator" }))
        .await
        .assert_redirect_back();
    let answer = cloud.tokens.authenticate("alice", &again, "198.51.100.7");
    assert!(answer.await.is_err());
}

#[laravel::test(app = support::app)]
async fn a_new_password_ends_app_passwords_when_asked_and_always_on_a_reset(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let account = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &account).await;
    let cloud = app.resolve::<Cloud>().await;
    let works = async || {
        let answer = cloud.tokens.authenticate("alice", &secret, "198.51.100.7");
        answer.await.is_ok()
    };
    let change = async |from: &str, to: &str, end_app_access: bool| {
        let signed_in = app
            .post("/login")
            .form([("login", "alice"), ("password", from)])
            .await;
        app.put("/account/password")
            .with_cookies_from(&signed_in)
            .from("/account/security")
            .json(json!({
                "currentPassword": from,
                "newPassword": to,
                "endAppAccess": end_app_access,
            }))
            .await
            .assert_redirect_back();
    };

    change(support::PASSWORD, "a second long password", false).await;
    assert!(works().await, "kept unless asked");
    change("a second long password", "a third long password", true).await;
    assert!(!works().await);

    a_reset_ends_app_passwords(&app, &admin, &account).await;

    assert_eq!(
        ended_access(&cloud).await,
        ["1 app passwords, 0 agent keys"; 2]
    );
}
