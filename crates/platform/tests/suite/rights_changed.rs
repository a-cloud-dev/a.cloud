use std::collections::BTreeMap;
use std::time::Duration;

use acloud_core::iam::By;
use acloud_core::testing::{groups, pending_rights as pending};
use acloud_core::users::UserUpdate;
use acloud_platform::Notice;
use acloud_rights::Error;
use acloud_rights::resources::{About, Change, Grantee, Member, Write};

use crate::harness::{Env, NOTES, user};
use crate::lists::acting;
use crate::rights_commit::{register, share, transaction};

async fn refused_after<F: Future<Output = ()>>(env: &Env, meanwhile: F) {
    let mut tx = transaction(env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();

    meanwhile.await;
    let committed = tx.commit().await;

    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_network_zone_added_meanwhile_ends_what_waits() {
    let env = Env::new().await;

    refused_after(&env, async {
        pending::add_network_zone(&env.cloud.db, "attic")
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exposure_policy_added_meanwhile_ends_what_waits() {
    let env = Env::new().await;
    pending::add_network_zone(&env.cloud.db, "attic")
        .await
        .unwrap();

    refused_after(&env, async {
        let mut c = env.cloud.db.acquire().await.unwrap();
        pending::add_exposure_policy(&mut c, NOTES, "attic")
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_the_asker_joins_meanwhile_ends_what_waits() {
    let env = Env::new().await;
    let group = groups::create(&env.cloud, "crew").await.unwrap().id;

    refused_after(&env, async {
        groups::set_members(&env.cloud, group, &[env.ada])
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_who_stops_being_one_meanwhile_commits_nothing() {
    let env = Env::new().await;
    user(&env.cloud, "second", "Second", true).await;

    refused_after(&env, async {
        let update = UserUpdate {
            display_name: "Ada Lovelace".into(),
            email: None,
            is_admin: false,
            is_disabled: false,
            quota_bytes: None,
        };
        env.cloud
            .users
            .update(&By::System("test"), env.ada, &update)
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_changed_while_the_commit_waits_for_a_lock_ends_what_waits() {
    let env = Env::new().await;
    pending::add_network_zone(&env.cloud.db, "attic")
        .await
        .unwrap();
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "p").await.unwrap();
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    let mut blocker = env.cloud.db.begin().await.unwrap();
    pending::lock_thing(&mut blocker, "p").await.unwrap();

    let meanwhile = async {
        while pending::waiting_for_a_lock(&env.cloud.db).await.unwrap() == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let mut c = env.cloud.db.acquire().await.unwrap();
        pending::add_exposure_policy(&mut c, NOTES, "attic")
            .await
            .unwrap();
        blocker.rollback().await.unwrap();
    };
    let (committed, ()) = tokio::join!(tx.commit(), meanwhile);

    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
    assert!(ways.shares(&by, "page", "p").await.unwrap().is_empty());
}

fn member(person: i64, actions: &[&str]) -> Member {
    Member {
        grantee: Grantee::User(person),
        actions: actions.iter().map(|one| (*one).to_owned()).collect(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notice_replays_only_what_it_is_about() {
    let env = Env::new().await;
    let db = &env.cloud.db;
    let people = pending::crowd(db, env.ada, 199).await.unwrap();
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "quiet").await.unwrap();
    let mut members = vec![member(env.ada, &["read", "share"])];
    members.extend(people.iter().map(|one| member(*one, &["read"])));
    for id in ["a", "b", "c", "d"] {
        ways.register_shared(&by, "page", id, &members)
            .await
            .unwrap();
    }
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    for id in ["a", "b", "c", "d"] {
        tx.pend(share(id, people[0], &["read", "share"]))
            .await
            .unwrap();
    }
    let notice = Notice {
        kind: "shared".into(),
        about: vec![("page".into(), "quiet".into())],
        path: "/p".into(),
        arguments: BTreeMap::new(),
        key: None,
    };
    let to = [env.bob.to_string()];

    for sent in 0..100 {
        let told = tx.notify(&to, &notice).await;
        assert!(told.is_ok(), "{sent}: {told:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_about_one_thing_still_knows_whom_the_call_has_named() {
    let env = Env::new().await;
    let carol = user(&env.cloud, "carol", "Carol", false).await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    for id in ["p", "q"] {
        ways.register(&by, "page", id).await.unwrap();
    }
    let mut change = Change::default();
    let named = Write::Share {
        kind: "page".into(),
        id: "q".into(),
        grantee: Grantee::User(carol),
        actions: vec!["read".into()],
    };
    ways.pend(&by, &mut change, named).await.unwrap();
    let about = About::PeopleOf {
        kind: "page",
        id: "p",
    };

    let mut reading = ways.seeing(&change).reading(&by, about).await.unwrap();

    assert!(pending::is_met(&mut reading, carol).await.unwrap());
}
