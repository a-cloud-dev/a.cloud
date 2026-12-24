use acloud_core::capabilities::{CapabilityError, Invocation, Principal};
use acloud_core::users::UserUpdate;

use crate::harness::{Env, NOTES, SCOPE, user};

async fn change(env: &Env, person: i64, email: Option<&str>, is_disabled: bool) {
    let found = env.cloud.users.find(person).await.unwrap();
    let update = UserUpdate {
        display_name: found.display_name,
        email: email.map(str::to_owned),
        is_admin: false,
        is_disabled,
        quota_bytes: None,
    };
    env.cloud.users.update(person, &update).await.unwrap();
}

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
    change(&env, gone, None, true).await;

    let lines = env
        .notes(&[&["find", "carol", "10"], &["parties", &gone.to_string()]])
        .await;

    assert_eq!(lines, ["ok:", "ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn account_names_come_in_the_order_they_were_asked_for() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let gone = user(&env.cloud, "carol", "Carol", false).await;
    change(&env, gone, None, true).await;

    let lines = env
        .notes(&[
            &["account"],
            &[
                "accounts",
                &bob,
                "999999",
                &ada,
                "x",
                &gone.to_string(),
                &bob,
            ],
            &["accounts"],
        ])
        .await;

    assert_eq!(lines, ["ok:ada", "ok:bob,none,ada,none,none,bob", "ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn people_are_found_by_account_name_and_confirmed_address_only() {
    let env = Env::new().await;
    let gone = user(&env.cloud, "carol", "Carol", false).await;
    change(&env, env.bob, Some("bob@example.org"), false).await;
    change(&env, gone, Some("carol@example.org"), true).await;
    env.cloud
        .profiles
        .set_identity(env.ada, "Ada Lovelace", Some("boss@example.org"))
        .await
        .unwrap();
    let mut too_many = vec!["by-address"];
    too_many.extend(["bob"; 201]);

    let lines = env
        .notes(&[
            &[
                "by-address",
                "mailto:Bob@example.org",
                "nobody@example.org",
                "ADA",
                "bob@example.org",
                "mailto:bob",
                "boss@example.org",
                "carol",
                "carol@example.org",
                "",
            ],
            &too_many,
        ])
        .await;

    let bob = format!("user:{}:Bob", env.bob);
    let ada = format!("user:{}:Ada Lovelace", env.ada);
    assert_eq!(
        lines[0],
        format!("ok:{bob},none,{ada},{bob},none,none,none,none,none")
    );
    assert!(lines[1].contains("at most 200"), "{}", lines[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn whom_the_directory_does_not_show_answers_like_nobody() {
    let env = Env::new().await;
    let hidden = user(&env.cloud, "carol", "Carol", false).await;
    change(&env, hidden, Some("carol@example.org"), true).await;
    let hidden = hidden.to_string();

    let lines = env
        .notes(&[
            &["find", "carol", "10"],
            &["parties", &hidden],
            &["accounts", &hidden],
            &["accounts", "999999"],
            &["by-address", "mailto:carol@example.org", "carol"],
            &["by-address", "mailto:nobody@example.org", "nobody"],
        ])
        .await;

    assert_eq!(lines[..2], ["ok:", "ok:"]);
    assert_eq!(lines[2], lines[3]);
    assert_eq!(lines[4], lines[5]);
    assert_eq!(lines[4], "ok:none,none");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_confirmed_address_wins_over_an_account_name_that_looks_like_it() {
    let env = Env::new().await;
    user(&env.cloud, "boss@example.org", "Mallory", false).await;
    change(&env, env.bob, Some("boss@example.org"), false).await;

    let found = env.done(env.ada, &["by-address", "boss@example.org"]).await;

    assert_eq!(found, format!("user:{}:Bob", env.bob));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_without_a_person_asks_the_directory_nothing() {
    let env = Env::new().await;
    let service = Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: NOTES.into(),
        digest: String::new(),
        principal: Principal::Service(NOTES.into()),
    };
    let bob = [env.bob.to_string()];
    let name = ["bob".to_owned()];

    let found = env.capabilities.find_parties(&service, "bob", 5).await;
    let accounts = env.capabilities.accounts(&service, &bob).await;
    let people = env.capabilities.parties_by_address(&service, &name).await;

    assert!(matches!(found, Err(CapabilityError::Denied)));
    assert!(matches!(accounts, Err(CapabilityError::Denied)));
    assert!(matches!(people, Err(CapabilityError::Denied)));
}
