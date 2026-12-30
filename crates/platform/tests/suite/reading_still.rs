use acloud_people::agents::NewAgentToken;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};

use crate::drive::{background, file, folder, give, own_file, root};
use crate::harness::Env;
use crate::reading_feed::allow;

fn person(env: &Env, person: i64) -> Invocation {
    Invocation {
        principal: Principal::User(person),
        ..background(env)
    }
}

async fn still(env: &Env, by: &Invocation, named: Option<i64>, nodes: &[i64]) -> Vec<i64> {
    let ids: Vec<String> = nodes.iter().map(ToString::to_string).collect();
    let named = named.map(|person| person.to_string());
    env.capabilities
        .drive
        .still(by, named.as_deref(), &ids)
        .await
        .expect("still")
        .iter()
        .map(|id| id.parse().expect("an id"))
        .collect()
}

async fn key(env: &Env, person: i64, folder: i64) -> i64 {
    let new = NewAgentToken {
        name: "helper".into(),
        scopes: 1,
        folder_ids: vec![folder],
        days: 30,
        apps: vec![],
    };
    let issued = env.cloud.agents.issue(person, new).await;
    issued.expect("a key").0.id
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_the_app_may_still_read_is_answered() {
    let env = Env::new().await;
    let agreed = own_file(&env, env.ada, "agreed.pdf").await;
    let chosen = own_file(&env, env.ada, "chosen.txt").await;
    let neither = own_file(&env, env.ada, "neither.txt").await;
    let theirs = own_file(&env, env.bob, "theirs.pdf").await;
    give(&env, env.ada, chosen, false).await.unwrap();
    allow(&env, env.ada, false).await;

    let asked = [theirs, neither, chosen, 999_999, agreed, chosen];
    let found = still(&env, &person(&env, env.ada), None, &asked).await;
    assert_eq!(found, [chosen, agreed]);
    let named = still(&env, &background(&env), Some(env.ada), &asked).await;
    assert_eq!(named, [chosen, agreed]);
    assert!(
        still(&env, &person(&env, env.bob), None, &asked)
            .await
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn inside_an_agents_call_only_its_folders_answer() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let open = folder(&env, env.ada, home, "for the agent").await;
    let inside = file(&env, env.ada, open, "inside.pdf", "1").await;
    let outside = own_file(&env, env.ada, "outside.pdf").await;
    allow(&env, env.ada, false).await;
    let token = key(&env, env.ada, open).await;
    let agent = Invocation {
        agent_key: Some(token),
        ..person(&env, env.ada)
    };

    let found = still(&env, &agent, None, &[outside, inside]).await;
    assert_eq!(found, [inside]);
    let job = Invocation {
        agent_key: Some(token),
        ..background(&env)
    };
    assert_eq!(
        still(&env, &job, Some(env.ada), &[outside, inside]).await,
        [inside]
    );

    let stranger = Invocation {
        agent_key: Some(key(&env, env.bob, root(&env, env.bob).await).await),
        ..background(&env)
    };
    assert!(
        still(&env, &stranger, Some(env.ada), &[inside])
            .await
            .is_empty()
    );
    env.cloud.agents.revoke(env.ada, token).await.unwrap();
    assert!(still(&env, &agent, None, &[inside]).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_cannot_name_a_person_and_more_than_500_are_refused() {
    let env = Env::new().await;
    let port = Invocation {
        is_unattended: false,
        ..background(&env)
    };
    let drive = &env.capabilities.drive;
    let named = env.ada.to_string();

    let guest = drive.still(&port, Some(&named), &["1".to_owned()]).await;
    assert!(matches!(guest, Err(CapabilityError::Denied)));
    let many = vec!["1".to_owned(); 501];
    let refused = drive.still(&person(&env, env.ada), None, &many).await;
    assert!(matches!(refused, Err(CapabilityError::Invalid(_))));
}
