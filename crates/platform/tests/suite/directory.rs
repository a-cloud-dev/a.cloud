use acloud_apps::{Change, ComponentGrant};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_core::users::UserUpdate;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};

use crate::harness::{Env, NOTES, OTHER, SCOPE, user};

async fn change(env: &Env, person: i64, email: Option<&str>, is_disabled: bool) {
    let found = env.cloud.users.find(person).await.unwrap();
    let update = UserUpdate {
        display_name: found.display_name,
        email: email.map(str::to_owned),
        is_admin: false,
        is_disabled,
        quota_bytes: None,
    };
    env.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), person, &update)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn people_and_groups_are_found_by_name_and_named_by_id() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let group = acloud_core::testing::groups::create(&env.cloud, "Lovers of tea")
        .await
        .unwrap()
        .id;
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

    let found = env.capabilities.directory.find(&service, "bob", 5).await;
    let accounts = env.capabilities.directory.accounts(&service, &bob).await;
    let people = env.capabilities.directory.by_address(&service, &name).await;

    assert!(matches!(found, Err(CapabilityError::Denied)));
    assert!(matches!(accounts, Err(CapabilityError::Denied)));
    assert!(matches!(people, Err(CapabilityError::Denied)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_members_of_a_group_come_in_pages_and_who_left_is_out_at_once() {
    let env = Env::new().await;
    let gone = user(&env.cloud, "carol", "Carol", false).await;
    change(&env, gone, None, true).await;
    let group = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    let empty = acloud_core::testing::groups::create(&env.cloud, "Empty")
        .await
        .unwrap()
        .id;
    let all = [env.ada, env.bob, gone];
    acloud_core::testing::groups::set_members(&env.cloud, group, &all)
        .await
        .unwrap();
    let (id, first) = (group.to_string(), env.ada.min(env.bob).to_string());

    let lines = env
        .notes(&[
            &["members", &id, "", "10"],
            &["members", &id, "", "1"],
            &["members", &id, &first, "10"],
            &["members", &empty.to_string(), "", "10"],
            &["members", "999999", "", "10"],
            &["members", "pilots", "", "10"],
            &["members", &id, "x", "10"],
        ])
        .await;

    let (ada, bob) = (
        format!("user:{}:Ada Lovelace", env.ada),
        format!("user:{}:Bob", env.bob),
    );
    assert_eq!(lines[0], format!("ok:{ada},{bob}"));
    assert_eq!(lines[1], format!("ok:{ada}"));
    assert_eq!(lines[2], format!("ok:{bob}"));
    assert_eq!(lines[3], "ok:");
    assert!(lines[4].starts_with("err:not-found"), "{lines:?}");
    assert_eq!(lines[4], lines[5]);
    assert!(lines[6].starts_with("err:invalid"), "{lines:?}");

    acloud_core::testing::groups::set_members(&env.cloud, group, &[env.ada])
        .await
        .unwrap();
    let left = env.notes(&[&["members", &id, "", "10"]]).await;
    assert_eq!(left, [format!("ok:{ada}")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_who_is_in_a_group_and_an_administrator_read_its_members() {
    let env = Env::new().await;
    let theirs = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    let council = acloud_core::testing::groups::create(&env.cloud, "Works council")
        .await
        .unwrap()
        .id;
    let off = user(&env.cloud, "dora", "Dora", false).await;
    acloud_core::testing::groups::set_members(&env.cloud, theirs, &[env.bob])
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, council, &[off])
        .await
        .unwrap();
    let (theirs, council) = (theirs.to_string(), council.to_string());
    let as_bob = async || {
        let steps: [&[&str]; 4] = [
            &["members", &theirs, "", "10"],
            &["members", &council, "", "10"],
            &["members", "999999", "", "10"],
            &["members", "council", "", "10"],
        ];
        env.run(NOTES, env.bob, "main", &steps).await
    };

    let lines = as_bob().await;
    assert_eq!(lines[0], format!("ok:user:{}:Bob", env.bob));
    assert!(lines[1].starts_with("err:denied"), "{lines:?}");
    assert_eq!(lines[1], lines[2]);
    assert_eq!(lines[1], lines[3]);
    let seen = env.notes(&[&["members", &council, "", "10"]]).await;
    assert_eq!(seen, [format!("ok:user:{off}:Dora")]);

    let theirs = theirs.parse().unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, theirs, &[env.ada])
        .await
        .unwrap();
    assert_eq!(as_bob().await[0], lines[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_reads_only_groups_that_were_given_something_of_its_plugin() {
    let env = Env::new().await;
    let given = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    let other = acloud_core::testing::groups::create(&env.cloud, "Crane drivers")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, given, &[env.bob])
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, other, &[env.bob])
        .await
        .unwrap();
    let share = format!("group:{given}");
    env.notes(&[
        &["register", "page", "p1"],
        &["grant", "page", "p1", &share, "read"],
    ])
    .await;
    let service = |plugin: &str| Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: plugin.into(),
        digest: String::new(),
        principal: Principal::Service(plugin.into()),
    };
    let ask = async |who: &Invocation, group: i64| {
        let group = group.to_string();
        env.capabilities
            .directory
            .members(who, &group, None, 10)
            .await
    };

    let found = ask(&service(NOTES), given).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, env.bob.to_string());
    for (who, group) in [(NOTES, other), (NOTES, 999_999), (OTHER, given)] {
        let refused = ask(&service(who), group).await;
        assert!(matches!(refused, Err(CapabilityError::Denied)), "{who}");
    }
}

async fn take_the_directory_away(env: &Env) {
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "acloud:platform/directory",
        resource: None,
    };
    committed(&env.cloud, async |tx| {
        acloud_apps::permit(tx, SCOPE, Change::Revoke(grant), &By::System("test")).await
    })
    .await
    .unwrap();
}

async fn tried(env: &Env, grantee: &str) -> [String; 3] {
    let member = format!("{grantee}=read");
    let mine = format!("{}=share,read", env.ada);
    let id = grantee.replace(':', "-");
    let lines = env
        .notes(&[
            &["shared", "page", &id, &mine, &member],
            &["grant", "page", "own", grantee, "read"],
            &["transfer", "page", "own", grantee],
        ])
        .await;
    lines.try_into().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_directory_nobody_becomes_known_by_being_named() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let group = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, group, &[env.bob])
        .await
        .unwrap();
    take_the_directory_away(&env).await;
    env.notes(&[&["register", "page", "own"]]).await;
    let guessed = [bob.clone(), format!("group:{group}")];
    let nobody = ["999999", "group:999999"];

    for (guessed, nobody) in guessed.iter().zip(nobody) {
        let answered = tried(&env, guessed).await;
        assert_eq!(answered[..2], tried(&env, nobody).await[..2], "{guessed}");
        assert!(answered.iter().all(|line| !line.starts_with("ok")));
    }
    let named = env.notes(&[&["lookup", &ada, &bob]]).await;
    assert_eq!(named, ["ok:Ada Lovelace"]);

    env.as_user(env.bob, &["whoami"]).await;
    let now = env.notes(&[&["grant", "page", "own", &bob, "read"]]).await;
    assert!(now[0].starts_with("ok"), "{}", now[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_directory_an_app_names_only_people_it_met() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    take_the_directory_away(&env).await;
    let asked: &[&str] = &["lookup", &ada, &bob];

    let before = env.notes(&[asked]).await;
    env.as_user(env.bob, &["whoami"]).await;
    let after = env.notes(&[asked]).await;

    assert_eq!(before, ["ok:Ada Lovelace"]);
    assert_eq!(after, ["ok:Ada Lovelace,Bob"]);
}
