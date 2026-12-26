use acloud_core::testing::plugin_fill;
use acloud_core::users::UserUpdate;

use crate::harness::{Env, NOTES};
use crate::notifications::bell;
use crate::search::{found, index};

const SHARE: &[&str] = &["grant", "page", "p1", "everyone", "read"];

async fn as_bob(env: &Env, step: &[&str]) -> String {
    env.run(NOTES, env.bob, "main", &[step]).await.remove(0)
}

pub(crate) async fn set_disabled(env: &Env, is_disabled: bool) {
    let update = UserUpdate {
        display_name: "Bob".into(),
        email: None,
        is_admin: false,
        is_disabled,
        quota_bytes: None,
    };
    env.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), env.bob, &update)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resource_shared_with_everyone_is_held_by_every_enabled_person() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    let check: &[&str] = &["check", NOTES, "page", "p1", "read"];
    let listed: &[&str] = &["accessible", "page", "read", "", "10"];
    let allowed: &[&str] = &["allowed", "page", "p1", "read", &bob];
    env.notes(&[&["register", "page", "p1"]]).await;
    assert_eq!(as_bob(&env, check).await, "ok:false");

    let lines = env.notes(&[SHARE, &["grants", "page", "p1"]]).await;

    let share = lines[0].trim_start_matches("ok:").to_owned();
    assert_eq!(lines[1], format!("ok:{share}|everyone|read"), "{lines:?}");
    assert_eq!(as_bob(&env, check).await, "ok:true");
    assert_eq!(as_bob(&env, listed).await, "ok:p1=read|");
    let write = ["check", NOTES, "page", "p1", "write"];
    assert_eq!(as_bob(&env, &write).await, "ok:false");
    assert_eq!(env.notes(&[allowed]).await, [format!("ok:{bob}")]);

    set_disabled(&env, true).await;
    assert_eq!(env.notes(&[allowed]).await, ["ok:"]);
    set_disabled(&env, false).await;

    env.notes(&[&["revoke", &share]]).await;
    assert_eq!(as_bob(&env, check).await, "ok:false");
    assert_eq!(as_bob(&env, listed).await, "ok:|");
}

#[tokio::test(flavor = "multi_thread")]
async fn search_and_notices_reach_everyone_the_resource_is_shared_with() {
    let env = Env::new().await;
    let send: &[&str] = &["notify", "shared", "p1", "", "everyone"];
    let put: &[&str] = &["index", "e1", "p1", "Quarterly zeppelin"];
    let alone = env.notes(&[&["register", "page", "p1"], put, send]).await;
    index(&env).await;
    assert_eq!(alone[2], "ok:1", "{alone:?}");
    assert!(found(&env, env.bob, "zeppelin").await.is_empty());
    assert!(bell(&env, env.bob).await.is_empty());

    let shared = env.notes(&[SHARE, send]).await;

    assert_eq!(shared[1], "ok:2", "{shared:?}");
    assert_eq!(bell(&env, env.bob).await.len(), 1);
    assert_eq!(found(&env, env.bob, "zeppelin").await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_who_may_share_gives_to_everyone_and_everyone_can_manage() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let both = [format!("{ada}=share,read"), format!("{bob}=read")];
    env.notes(&[&["shared", "page", "p1", &both[0], &both[1]]])
        .await;
    assert!(as_bob(&env, SHARE).await.starts_with("err:denied:"));

    let lines = env
        .notes(&[
            &["grant", "page", "p1", "everyone", "share,read"],
            &["grants", "page", "p1"],
        ])
        .await;
    let own = lines[1]
        .trim_start_matches("ok:")
        .split(';')
        .find(|entry| entry.contains(&format!("|user {ada}|")))
        .and_then(|entry| entry.split('|').next())
        .unwrap()
        .to_owned();

    assert_eq!(env.notes(&[&["revoke", &own]]).await, ["ok:"]);
    let everyone = lines[0].trim_start_matches("ok:");
    let last = as_bob(&env, &["revoke", everyone]).await;
    assert!(last.starts_with("err:conflict:"), "{last}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notice_to_everyone_stops_at_five_thousand_people() {
    let env = Env::new().await;
    let group = acloud_core::testing::groups::create(&env.cloud, "fillers")
        .await
        .unwrap()
        .id;
    plugin_fill::fill_people(&env.cloud.db, 5000, group)
        .await
        .unwrap();
    env.notes(&[&["register", "page", "p1"], SHARE]).await;

    let lines = env
        .notes(&[&["notify", "shared", "p1", "", "everyone"]])
        .await;

    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_tells_fifty_thousand_people_an_hour_at_most() {
    let env = Env::new().await;
    let group = acloud_core::testing::groups::create(&env.cloud, "fillers")
        .await
        .unwrap()
        .id;
    plugin_fill::fill_people(&env.cloud.db, 4000, group)
        .await
        .unwrap();
    let send: &[&str] = &["notify", "shared", "p1", "", "everyone"];
    env.notes(&[&["register", "page", "p1"], SHARE]).await;

    let lines = env.notes(&[send; 13]).await;

    assert!(
        lines[..12].iter().all(|line| line == "ok:4002"),
        "{lines:?}"
    );
    assert!(lines[12].starts_with("err:limit:"), "{lines:?}");
}
