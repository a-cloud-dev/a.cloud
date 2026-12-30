use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::users::UserUpdate;
use laravel::testing::prelude::*;

use crate::support;

#[laravel::test(app = support::app)]
async fn an_account_with_a_limit_of_nothing_is_suspended_and_restored(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let limit_of_nothing = UserUpdate {
        display_name: "Bob".into(),
        email: None,
        is_admin: false,
        is_disabled: false,
        quota_bytes: Some(0),
    };
    cloud
        .users
        .update(&By::System("test"), bob.user.id, &limit_of_nothing)
        .await
        .unwrap();

    for suspended in [true, false] {
        app.put(format!("/admin/users/{}/suspension", bob.user.id))
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .json(serde_json::json!({ "isSuspended": suspended }))
            .await
            .assert_status(302);
        let now = cloud.users.find(bob.user.id).await.unwrap();
        assert_eq!(now.is_disabled, suspended);
        assert_eq!(
            (now.display_name.as_str(), now.quota_bytes),
            ("Bob", Some(0))
        );
    }
}
