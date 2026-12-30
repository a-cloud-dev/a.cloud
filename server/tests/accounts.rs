use crate::support;
use acloud_core::Cloud;
use acloud_core::users::UserUpdate;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn setup_creates_the_first_administrator_only_once(app: Application) {
    let form = [
        ("username", "root"),
        ("displayName", "Root"),
        ("password", support::PASSWORD),
    ];

    app.post("/setup")
        .form(form)
        .await
        .assert_redirect_to("/files")
        .assert_authenticated();
    app.post("/setup").form(form).await.assert_forbidden();

    let cloud = app.resolve::<Cloud>().await;
    assert_eq!(cloud.users.count().await.expect("count"), 1);
    assert!(
        cloud
            .users
            .find_by_username("root")
            .await
            .expect("root")
            .is_admin
    );
}

#[laravel::test(app = support::app)]
async fn members_log_in_with_a_username_and_wrong_passwords_are_refused(app: Application) {
    let account = support::member(&app, "alice", false).await;

    app.post("/login")
        .from("/login")
        .form([("login", "alice"), ("password", "not the password")])
        .await
        .assert_invalid(&["login"])
        .assert_guest();
    app.post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_redirect_to("/files")
        .assert_authenticated_as(&account);
}

#[laravel::test(app = support::app)]
async fn repeated_failed_logins_are_throttled_even_for_the_right_password(app: Application) {
    let _clock = app.freeze_time();
    support::member(&app, "alice", false).await;
    for _ in 0..5 {
        app.post("/login")
            .with_ip([203, 0, 113, 9])
            .form([("login", "alice"), ("password", "wrong password")])
            .await
            .assert_invalid(&["login"]);
    }

    app.post("/login")
        .with_ip([203, 0, 113, 9])
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(&[("login", "login_throttled")])
        .assert_guest();
}

#[laravel::test(app = support::app)]
async fn a_forged_forwarded_header_does_not_escape_the_login_throttle(app: Application) {
    let _clock = app.freeze_time();
    support::member(&app, "alice", false).await;
    for attempt in 0..5 {
        app.post("/login")
            .with_ip([203, 0, 113, 9])
            .header("x-forwarded-for", format!("198.51.100.{attempt}"))
            .form([("login", "alice"), ("password", "wrong password")])
            .await
            .assert_invalid(&["login"]);
    }

    app.post("/login")
        .with_ip([203, 0, 113, 9])
        .header("x-forwarded-for", "198.51.100.200")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
        .assert_invalid_messages(&[("login", "login_throttled")]);
}

#[laravel::test(app = support::app)]
async fn state_changing_requests_without_a_csrf_token_are_refused(app: Application) {
    let account = support::member(&app, "alice", false).await;

    app.post("/logout")
        .acting_as(&account)
        .with_session(crate::support::confirmed())
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_forbidden()
        .assert_header("x-csrf-error", "token-mismatch");
}

#[laravel::test(app = support::app)]
async fn administration_needs_an_administrator(app: Application) {
    let member = support::member(&app, "alice", false).await;
    let admin = support::member(&app, "root", true).await;

    app.get("/admin").await.assert_redirect();
    app.get("/admin")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.get("/admin/users")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post("/admin/users")
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(json!({"username": "mallory", "password": support::PASSWORD}))
        .await
        .assert_forbidden();
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Home")
        .has("stats.users")
        .has("stats.groups")
        .has("stats.eventsToday");
    app.get("/admin/permissions")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Permissions");
    app.get("/admin/permissions")
        .acting_as(&member)
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn administrators_create_users_and_duplicates_name_the_field(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let body = [
        ("username", "bob"),
        ("displayName", "Bob"),
        ("password", support::PASSWORD),
    ];

    app.post("/admin/users")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .form(body)
        .await
        .assert_redirect_back();
    app.post("/admin/users")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .form(body)
        .await
        .assert_invalid(&["username"]);
}

#[laravel::test(app = support::app)]
async fn logging_out_ends_the_session_for_every_later_request(app: Application) {
    support::member(&app, "alice", false).await;
    let login = app
        .post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;
    login.assert_redirect_to("/files");

    app.get("/files")
        .with_cookies_from(&login)
        .await
        .assert_ok();
    let logout = app.post("/logout").with_cookies_from(&login).await;
    logout.assert_redirect_to("/login").assert_guest();

    app.get("/files")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/login");
    app.get("/files")
        .with_cookies_from(&logout)
        .await
        .assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn what_a_page_loads_by_itself_is_refused_to_a_guest_and_not_led_to_the_sign_in(
    app: Application,
) {
    support::member(&app, "alice", false).await;

    let reload = app.get("/files").header("x-page-reload", "on").await;
    assert_eq!(reload.status().as_u16(), 401);

    app.get("/files").await.assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn api_failures_use_the_api_error_shape(app: Application) {
    let account = support::member(&app, "alice", false).await;

    app.get("/files/999999")
        .acting_as(&account)
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json(json!({"code": "not_found"}));
    app.get("/share-targets")
        .header("accept", "application/json")
        .await
        .assert_json(json!({"code": "unauthorized"}));
}

#[laravel::test(app = support::app)]
async fn passwords_change_only_with_the_current_password_and_keep_the_session(app: Application) {
    support::member(&app, "alice", false).await;
    let login = app
        .post("/login")
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;

    app.put("/account/password")
        .with_cookies_from(&login)
        .from("/account/security")
        .form([
            ("currentPassword", "wrong"),
            ("newPassword", "another long password"),
        ])
        .await
        .assert_invalid(&["currentPassword"]);
    let changed = app
        .put("/account/password")
        .with_cookies_from(&login)
        .from("/account/security")
        .form([
            ("currentPassword", support::PASSWORD),
            ("newPassword", "another long password"),
        ])
        .await;
    changed.assert_redirect_back();

    app.get("/files")
        .with_cookies_from(&changed)
        .await
        .assert_ok();
    app.get("/files")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn an_address_signs_its_owner_in_even_if_somebody_is_called_like_it(app: Application) {
    const ADDRESS: &str = "ben@example.org";
    const EVES: &str = "another long password";
    support::member(&app, "root", true).await;
    let eve = support::member(&app, ADDRESS, false).await;
    let ben = support::member(&app, "ben", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let update = UserUpdate {
        display_name: "Ben".to_owned(),
        email: Some(ADDRESS.to_owned()),
        is_admin: false,
        is_disabled: false,
        quota_bytes: None,
    };
    cloud
        .users
        .update(&acloud_core::iam::By::System("test"), ben.user.id, &update)
        .await
        .expect("ben");
    let changed = cloud
        .users
        .change_password(
            eve.user.id,
            EVES.to_owned(),
            acloud_core::users::PasswordBy::Owner { keep_apps: true },
        )
        .await;
    changed.expect("eve");

    app.post("/login")
        .from("/login")
        .form([("login", ADDRESS), ("password", EVES)])
        .await
        .assert_invalid(&["login"])
        .assert_guest();
    app.post("/login")
        .form([("login", ADDRESS), ("password", support::PASSWORD)])
        .await
        .assert_redirect_to("/files")
        .assert_authenticated_as(&ben);
}

fn app_with_the_password_cost_of_production() -> Application {
    support::app_with_envs([("BCRYPT_ROUNDS", "12")])
}

async fn sign_in(app: &Application, password: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", "root"), ("password", password)])
        .await;
    response.assert_authenticated();
    response
}

async fn assert_signed_in(app: &Application, session: &TestResponse) {
    app.get("/files")
        .with_cookies_from(session)
        .await
        .assert_ok();
}

#[laravel::test(app = app_with_the_password_cost_of_production)]
async fn a_second_sign_in_keeps_the_first_session_of_a_new_account(app: Application) {
    let laptop = app
        .post("/setup")
        .form([("username", "root"), ("password", support::PASSWORD)])
        .await;
    laptop.assert_authenticated();

    let phone = sign_in(&app, support::PASSWORD).await;

    assert_signed_in(&app, &laptop).await;
    assert_signed_in(&app, &phone).await;
}

#[laravel::test(app = app_with_the_password_cost_of_production)]
async fn a_second_sign_in_keeps_the_session_that_changed_the_password(app: Application) {
    let new_password = "another long password";
    support::member(&app, "root", true).await;
    let laptop = sign_in(&app, support::PASSWORD).await;
    let tablet = sign_in(&app, support::PASSWORD).await;
    let changed = app
        .put("/account/password")
        .with_cookies_from(&laptop)
        .from("/account/security")
        .form([
            ("currentPassword", support::PASSWORD),
            ("newPassword", new_password),
        ])
        .await;
    changed.assert_redirect_back();
    app.get("/files")
        .with_cookies_from(&tablet)
        .await
        .assert_redirect_to("/login");

    let phone = sign_in(&app, new_password).await;

    assert_signed_in(&app, &changed).await;
    assert_signed_in(&app, &phone).await;
}

#[laravel::test(app = support::app)]
async fn a_storage_limit_of_nothing_or_less_is_refused(app: Application) {
    let admin = support::member(&app, "root", true).await;
    for quota in [0, -5] {
        let new = serde_json::json!({"username": "bob", "displayName": "Bob", "password": support::PASSWORD, "quotaBytes": quota});
        let changes = serde_json::json!({"displayName": "Root", "quotaBytes": quota});
        let invite = serde_json::json!({"email": "eve@example.org", "quotaBytes": quota});
        for response in [
            app.post("/admin/users")
                .acting_as(&admin)
                .with_session(crate::support::confirmed())
                .json(new)
                .await,
            app.put(format!("/admin/users/{}", admin.user.id))
                .acting_as(&admin)
                .with_session(crate::support::confirmed())
                .json(changes)
                .await,
            app.post("/admin/invitations")
                .acting_as(&admin)
                .with_session(crate::support::confirmed())
                .json(invite)
                .await,
        ] {
            response.assert_status(422);
            assert_eq!(response.json()["field"], "quotaBytes");
        }
    }
}
