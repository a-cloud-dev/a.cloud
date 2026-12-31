use acloud_core::testing::pending_rights as pending;
use acloud_rights::Error;
use acloud_rights::resources::{About, Change, Grantee, Write};

use crate::harness::Env;
use crate::lists::acting;
use crate::rights_checked::{member, words};
use crate::rights_commit::{register, share, transaction};

async fn crowd(env: &Env, count: i32) -> Vec<i64> {
    let db = &env.cloud.db;
    pending::crowd(db, env.ada, count).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn one_member_leaves_each_of_three_full_lists_in_one_transaction() {
    let env = Env::new().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    let people = crowd(&env, 199).await;
    let mut shares = Vec::new();
    for id in ["a", "b", "c"] {
        let mut members = vec![member(env.ada, &["read", "share"])];
        members.extend(people.iter().map(|one| member(*one, &["read"])));
        ways.register_shared(&by, "page", id, &members)
            .await
            .unwrap();
        shares.push(ways.shares(&by, "page", id).await.unwrap()[1].id);
    }
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();

    for share in shares {
        tx.pend(Write::Revoke { share }).await.unwrap();
    }
    tx.commit().await.unwrap();

    assert_eq!(ways.shares(&by, "page", "a").await.unwrap().len(), 199);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transaction_takes_250_changes_and_names_share_many() {
    let env = Env::new().await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();
    for _ in 1..250 {
        tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    }

    let one_more = tx.pend(share("p", env.bob, &["read"])).await;

    assert!(
        matches!(&one_more, Err(Error::Limit(said)) if said.contains("share_many")),
        "{one_more:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_transaction_holds_and_records_is_bounded() {
    let env = Env::new().await;
    let people = crowd(&env, 200).await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();
    let many = || Write::ShareMany {
        kind: "page".into(),
        id: "p".into(),
        members: people.iter().map(|one| member(*one, &["read"])).collect(),
    };
    for _ in 0..4 {
        tx.pend(many()).await.unwrap();
    }

    let fifth = tx.pend(many()).await;

    assert!(matches!(fifth, Err(Error::Limit(_))), "{fifth:?}");
}

async fn full_lists(env: &Env, people: &[i64], count: usize) -> Vec<String> {
    let ways = &env.capabilities.resources;
    let by = acting(env, env.ada, "main");
    let mut lists = Vec::new();
    for at in 0..count {
        let id = format!("list-{at}");
        let mut members = vec![member(env.ada, &["read", "share"])];
        members.extend(people.iter().map(|one| member(*one, &["read"])));
        ways.register_shared(&by, "page", &id, &members)
            .await
            .unwrap();
        lists.push(id);
    }
    lists
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transaction_holds_a_bounded_number_of_rows_it_has_not_changed() {
    let env = Env::new().await;
    let people = crowd(&env, 199).await;
    let lists = full_lists(&env, &people, 51).await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    let remove = |id: &String| Write::Unregister {
        kind: "page".into(),
        id: id.clone(),
    };
    for id in &lists[..49] {
        tx.pend(remove(id)).await.unwrap();
    }

    let mut refused = tx.pend(remove(&lists[49])).await;
    if refused.is_ok() {
        refused = tx.pend(remove(&lists[50])).await;
    }

    assert!(matches!(refused, Err(Error::Limit(_))), "{refused:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_about_everything_replay_a_bounded_number_of_rows() {
    let env = Env::new().await;
    let people = crowd(&env, 199).await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    let mut change = Change::default();
    for id in full_lists(&env, &people, 4).await {
        let write = Write::Share {
            kind: "page".into(),
            id,
            grantee: Grantee::User(people[0]),
            actions: words(&["read", "share"]),
        };
        ways.pend(&by, &mut change, write).await.unwrap();
    }
    let seeing = ways.seeing(&change);

    let mut answered = 0;
    let ended = loop {
        match seeing.reading(&by, About::Anything).await {
            Ok(_) if answered < 200 => answered += 1,
            other => break other.map(|_| ()),
        }
    };

    assert!(matches!(ended, Err(Error::Limit(_))), "{ended:?}");
    assert!(answered >= 30, "{answered}");
}
