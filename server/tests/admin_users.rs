#![expect(clippy::expect_used)]

use crate::support;
use acloud_base::Ask;
use acloud_base::audit::search;
use acloud_core::Cloud;
use acloud_core::identity::NewLoginSession;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test(app = support::app)]
async fn only_administrators_reach_the_user_management_routes(app: Application) {
    support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;
    let id = member.user.id;

    for path in [
        format!("/admin/users/{id}"),
        "/admin/users?role=admin".to_owned(),
    ] {
        app.get(path).acting_as(&member).await.assert_forbidden();
    }
    app.post("/admin/users/import")
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(json!({"csv": "username\nx", "dryRun": true, "allOrNothing": false}))
        .await
        .assert_forbidden();
    app.post("/admin/invitations")
        .acting_as(&member).with_session(crate::support::confirmed())
        .json(json!({"email": "a@example.org", "displayName": "", "groupIds": [], "quotaBytes": null, "validDays": 7}))
        .await
        .assert_forbidden();
    app.put(format!("/admin/users/{id}/groups"))
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(json!({"groupIds": []}))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/users/{id}/sessions"))
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn the_list_filters_by_role_status_group_and_second_factor(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let ann = support::member(&app, "ann", false).await;
    support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let staff = acloud_core::testing::groups::create(&cloud, "staff")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&cloud, staff.id, &[ann.user.id])
        .await
        .expect("members");

    app.get("/admin/users?role=admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Users")
        .has_count("users", 1);
    app.get(format!("/admin/users?group={}", staff.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("users", 1)
        .equals("users.0.username", "ann")
        .equals("filters.group", staff.id);
    app.get("/admin/users?status=disabled")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("users", 0);
    app.get("/admin/users?factor=no&role=member")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("users", 2)
        .has_count("groups", 1)
        .has_count("invitations", 0);
}

#[laravel::test(app = support::app)]
async fn the_detail_page_edits_groups(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let ann = support::member(&app, "ann", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let staff = acloud_core::testing::groups::create(&cloud, "staff")
        .await
        .expect("group");
    let id = ann.user.id;

    app.put(format!("/admin/users/{id}/groups"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(json!({"groupIds": [staff.id]}))
        .await
        .assert_redirect();
    app.get(format!("/admin/users/{id}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/User")
        .equals("detail.user.username", "ann")
        .has_count("detail.groups", 1)
        .equals("detail.factors.totp", false)
        .has_count("groups", 1);
    app.get("/admin/users/999999")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

async fn sign_in_twice(cloud: &Cloud, id: i64) {
    for agent in ["Firefox", "Chrome"] {
        cloud
            .identity
            .sessions
            .create(NewLoginSession {
                user_id: id,
                method: "password".to_owned(),
                ip: "10.0.0.1".to_owned(),
                user_agent: agent.to_owned(),
                sso: None,
            })
            .await
            .expect("session");
    }
}

#[laravel::test(app = support::app)]
async fn the_detail_page_ends_sessions(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let ann = support::member(&app, "ann", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let id = ann.user.id;
    sign_in_twice(&cloud, id).await;

    app.get(format!("/admin/users/{id}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("detail.sessions", 2);
    let first = cloud.identity.sessions.list(id).await.expect("list")[0].id;
    app.delete(format!("/admin/users/{id}/sessions/{first}"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_redirect();
    assert_eq!(
        cloud.identity.sessions.list(id).await.expect("list").len(),
        1
    );
    app.delete(format!("/admin/users/{id}/sessions"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_redirect();
    assert!(
        cloud
            .identity
            .sessions
            .list(id)
            .await
            .expect("list")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn the_import_previews_then_creates(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let csv = "username,displayName,email\nnew.one,New One,one@example.org\nbad name,,";
    let preview = app
        .post("/admin/users/import")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(json!({"csv": csv, "dryRun": true, "allOrNothing": false}))
        .await;
    preview.assert_ok().assert_json(json!({
        "created": 0,
        "rows": [{"username": "new.one", "created": false, "problems": []}, {"problems": [{"code": "invalid_username"}]}]
    }));
    let done = app
        .post("/admin/users/import")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(json!({"csv": csv, "dryRun": false, "allOrNothing": false}))
        .await;
    done.assert_ok();
    let body = done.json();
    assert_eq!(body["created"], 1);
    assert!(
        body["rows"][0]["generatedPassword"]
            .as_str()
            .expect("password")
            .len()
            >= 16
    );
    let cloud = app.resolve::<Cloud>().await;
    assert!(cloud.users.find_by_username("new.one").await.is_ok());
    app.post("/admin/users/import")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(json!({"csv": "", "dryRun": true, "allOrNothing": false}))
        .await
        .assert_status(422);
}

async fn invite(app: &Application, admin: &app::support::Account, email: &str) -> (i64, String) {
    let created = app
        .post("/admin/invitations")
        .acting_as(admin).with_session(crate::support::confirmed())
        .json(json!({"email": email, "displayName": "", "groupIds": [], "quotaBytes": null, "validDays": 7}))
        .await;
    created.assert_ok();
    let body = created.json();
    let link = body["link"].as_str().expect("link");
    let token = link.rsplit('/').next().expect("token").to_owned();
    (body["invitation"]["id"].as_i64().expect("id"), token)
}

#[laravel::test(app = support::app)]
async fn an_invitation_link_shows_the_guest_a_form_and_only_for_a_real_token(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let (_, token) = invite(&app, &admin, "eve@example.org").await;
    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("invitations", 1);

    app.get(format!("/invite/{token}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Invite")
        .equals("invite.email", "eve@example.org");
    app.get("/invite/not-a-token").await.assert_not_found();
}

#[laravel::test(app = support::app)]
async fn an_invitation_link_works_once_and_is_audited_without_the_token(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let (_, token) = invite(&app, &admin, "eve@example.org").await;

    app.post(format!("/invite/{token}"))
        .form([("username", "eve"), ("password", support::PASSWORD)])
        .await
        .assert_redirect_to("/login");
    let cloud = app.resolve::<Cloud>().await;
    assert_eq!(
        cloud
            .users
            .find_by_username("eve")
            .await
            .expect("eve")
            .email
            .as_deref(),
        Some("eve@example.org")
    );
    let events = search(
        &mut cloud.base.connection().await.expect("connection"),
        &acloud_base::audit::Filter {
            action: Some("invitation.".to_owned()),
            ..Default::default()
        },
        &Ask::first(10),
    )
    .await
    .expect("audit")
    .items;
    assert_eq!(events.len(), 1);
    assert!(!format!("{:?}", events[0]).contains(&token));
    app.get(format!("/invite/{token}")).await.assert_not_found();
    app.post(format!("/invite/{token}"))
        .form([("username", "eve2"), ("password", support::PASSWORD)])
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn a_revoked_invitation_never_works(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let (id, token) = invite(&app, &admin, "fay@example.org").await;

    app.delete(format!("/admin/invitations/{id}"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_redirect();
    app.get(format!("/invite/{token}")).await.assert_not_found();
}

#[laravel::test(app = support::app)]
async fn the_group_page_lists_candidates_and_where_the_group_is_used(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let ann = support::member(&app, "ann", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let staff = acloud_core::testing::groups::create(&cloud, "staff")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&cloud, staff.id, &[admin.user.id])
        .await
        .expect("members");
    app.get(format!("/admin/groups/{}", staff.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Group")
        .has_count("members", 1)
        .has_count("candidates", 1)
        .equals("candidates.0.id", ann.user.id)
        .has_count("usage.teamFolders", 0)
        .has_count("usage.rules", 0);
}

#[laravel::test(app = support::app)]
async fn an_administrator_confirms_an_address_in_one_step(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .profiles
        .set_identity(mia.user.id, "Mia", Some("mia@example.org"))
        .await
        .expect("address");
    let path = format!("/admin/users/{}/email-confirmation", mia.user.id);

    app.post(path.clone())
        .acting_as(&mia)
        .with_session(crate::support::confirmed())
        .await
        .assert_forbidden();
    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("users.0.emailConfirmed", false);
    app.post(path)
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_redirect();

    let found = cloud.users.find(mia.user.id).await.expect("user");
    assert_eq!(found.confirmed_email(), Some("mia@example.org"));
}
