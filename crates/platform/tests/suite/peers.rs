use crate::harness::{Env, OTHER};
use acloud_core::iam::By;

#[tokio::test(flavor = "multi_thread")]
async fn an_app_learns_whether_an_app_it_names_is_installed() {
    let env = Env::new().await;

    let lines = env
        .notes(&[&["installed", OTHER], &["installed", "absent"]])
        .await;

    assert_eq!(lines, ["ok:true", "ok:false"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_is_switched_off_does_not_count_as_installed() {
    let env = Env::new().await;
    assert_eq!(env.notes(&[&["installed", OTHER]]).await, ["ok:true"]);

    env.cloud
        .plugins
        .installer
        .want(OTHER, false, &By::System("test"))
        .await
        .unwrap();

    assert_eq!(env.notes(&[&["installed", OTHER]]).await, ["ok:false"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_said_about_an_app_the_plugin_does_not_name() {
    let env = Env::new().await;

    let lines = env
        .notes(&[&["installed", "notes"], &["installed", "secret-app"]])
        .await;

    assert_eq!(lines[0], "ok:true");
    assert!(lines[1].starts_with("err:invalid:"), "{lines:?}");
    assert!(!lines[1].contains("secret-app"), "{lines:?}");
}
