use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};

use crate::harness::{Env, NOTES, OTHER, SCOPE, user};

const TOKYO: &str = "Asia/Tokyo";

async fn in_tokyo(env: &Env, name: &str) -> i64 {
    let person = user(&env.cloud, name, name, false).await;
    env.cloud
        .profiles
        .set_time_zone(person, TOKYO)
        .await
        .unwrap();
    person
}

fn service(env: &Env, plugin: &str) -> Invocation {
    Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: plugin.into(),
        digest: String::new(),
        principal: Principal::Service(plugin.into()),
        agent_key: None,
        is_unattended: false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn time_zones_come_in_the_order_asked_and_are_empty_when_none_is_kept() {
    let env = Env::new().await;
    let carol = in_tokyo(&env, "carol").await.to_string();
    let bob = env.bob.to_string();
    let mut too_many = vec!["time-zones"];
    too_many.extend([bob.as_str(); 201]);

    let lines = env
        .notes(&[
            &["time-zones", &bob, "999999", &carol, "x", &carol],
            &["time-zones"],
            &too_many,
        ])
        .await;

    assert_eq!(lines[0], "ok:none,none,Asia/Tokyo,none,Asia/Tokyo");
    assert_eq!(lines[1], "ok:");
    assert!(lines[2].contains("at most 200"), "{}", lines[2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_gets_only_the_zones_of_people_who_hold_something_of_its_plugin() {
    let env = Env::new().await;
    let given = in_tokyo(&env, "given").await;
    let member = in_tokyo(&env, "member").await;
    let stranger = in_tokyo(&env, "stranger").await;
    env.cloud
        .profiles
        .set_time_zone(env.ada, TOKYO)
        .await
        .unwrap();
    let group = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, group, &[member])
        .await
        .unwrap();
    let (person, team) = (given.to_string(), format!("group:{group}"));
    let shared = env
        .notes(&[
            &["register", "page", "p1"],
            &["grant", "page", "p1", &person, "read"],
            &["grant", "page", "p1", &team, "read"],
        ])
        .await;
    assert!(
        shared.iter().all(|line| line.starts_with("ok")),
        "{shared:?}"
    );
    let asked = [env.ada, given, member, stranger].map(|id| id.to_string());
    let ask = async |plugin: &str| {
        let by = service(&env, plugin);
        env.capabilities.directory.time_zones(&by, &asked).await
    };

    let tokyo = || Some(TOKYO.to_owned());
    assert_eq!(ask(NOTES).await.unwrap(), [tokyo(), tokyo(), tokyo(), None]);
    assert_eq!(ask(OTHER).await.unwrap(), [None, None, None, None]);

    env.notes(&[&["grant", "page", "p1", "everyone", "read"]])
        .await;
    assert_eq!(ask(NOTES).await.unwrap()[3], tokyo());

    let foreign = Invocation {
        plugin: OTHER.into(),
        ..service(&env, NOTES)
    };
    let refused = env
        .capabilities
        .directory
        .time_zones(&foreign, &asked)
        .await;
    assert!(matches!(refused, Err(CapabilityError::Denied)));
}
