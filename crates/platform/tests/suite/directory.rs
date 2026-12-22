use acloud_core::users::UserUpdate;

use crate::harness::{Env, user};

#[tokio::test(flavor = "multi_thread")]
async fn people_and_groups_are_found_by_name_and_named_by_id() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let group = env.cloud.groups.create("Lovers of tea").await.unwrap().id;
    let tea = format!("group:{group}");

    let lines = env
        .notes(&[
            &["find", "lov", "10"],
            &["find", "lov", "1"],
            &["find", "100%", "10"],
            &["parties", &bob.to_string(), &tea, "999999", "group:999999"],
        ])
        .await;

    assert_eq!(
        lines[0],
        format!("ok:user:{ada}:Ada Lovelace,group:{group}:Lovers of tea")
    );
    assert_eq!(lines[1], format!("ok:user:{ada}:Ada Lovelace"));
    assert_eq!(lines[2], "ok:");
    assert_eq!(
        lines[3],
        format!("ok:user:{bob}:Bob,group:{group}:Lovers of tea")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn disabled_accounts_are_neither_found_nor_named() {
    let env = Env::new().await;
    let gone = user(&env.cloud, "carol", "Carol", false).await;
    let update = UserUpdate {
        display_name: "Carol".into(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    env.cloud.users.update(gone, &update).await.unwrap();

    let lines = env
        .notes(&[&["find", "carol", "10"], &["parties", &gone.to_string()]])
        .await;

    assert_eq!(lines, ["ok:", "ok:"]);
}
