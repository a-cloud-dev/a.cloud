use crate::support;
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn the_last_member_of_a_group_can_be_removed(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let group = acloud_core::testing::groups::create(&cloud, "Staff")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&cloud, group.id, &[member.user.id])
        .await
        .expect("member");

    app.put(format!("/admin/groups/{}/members", group.id))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/groups")
        .json(json!({"userIds": []}))
        .await
        .assert_redirect_back();

    assert!(
        acloud_core::testing::groups::members(&cloud, group.id)
            .await
            .expect("members")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn the_users_page_names_its_paging_flag_in_camel_case(app: Application) {
    let admin = support::member(&app, "root", true).await;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("hasMore", false)
        .missing("has_more");
}

#[laravel::test(app = support::app)]
async fn connecting_a_client_flashes_its_name_to_the_next_page(app: Application) {
    let account = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let flow = cloud
        .tokens
        .start_flow("Desktop", "192.0.2.1")
        .await
        .expect("flow");

    app.post(format!("/login/flow/{}", flow.login_token))
        .acting_as(&account)
        .with_session(crate::support::confirmed())
        .with_session(
            serde_json::json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } }),
        )
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("connected", "Desktop");
}
