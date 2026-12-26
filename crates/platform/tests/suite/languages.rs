use acloud_core::testing::notices::listed;

use crate::harness::Env;

async fn titles(env: &Env, user: i64, reading: Option<&str>) -> Vec<String> {
    let listed = listed(&env.cloud.base, user, reading).await;
    listed.unwrap().into_iter().map(|one| one.title).collect()
}

async fn chooses(env: &Env, user: i64, language: &str) {
    let profiles = &env.cloud.profiles;
    profiles.remember_language(user, language).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_learns_the_language_of_the_person() {
    let env = Env::new().await;
    assert_eq!(env.notes(&[&["language"]]).await, ["ok:"]);

    chooses(&env, env.ada, "de").await;

    assert_eq!(env.notes(&[&["language"]]).await, ["ok:de"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notice_is_read_in_the_language_of_its_reader() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    chooses(&env, env.bob, "de").await;
    env.notes(&[
        &["register", "page", "p1"],
        &["grant", "page", "p1", &bob, "read"],
        &["notify", "shared", "p1", "", &bob],
    ])
    .await;

    let english = "P1 is shared with you";
    let german = "P1 ist für dich freigegeben";
    assert_eq!(titles(&env, env.bob, None).await, [german]);
    assert_eq!(titles(&env, env.bob, Some("en")).await, [english]);
    assert_eq!(titles(&env, env.bob, Some("fr")).await, [english]);
    chooses(&env, env.bob, "en").await;
    assert_eq!(titles(&env, env.bob, None).await, [english]);
}
