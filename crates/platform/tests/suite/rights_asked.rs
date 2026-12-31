use acloud_core::testing::pending_rights as pending;
use acloud_platform::PlatformTransaction;
use acloud_rights::resources::{Grantee, Resource, Write};
use acloud_store::Mode;

use crate::harness::{Env, NOTES};
use crate::lists::acting;
use crate::search::index;

fn page(id: &str) -> Resource {
    Resource {
        owner: NOTES.to_owned(),
        kind: "page".to_owned(),
        id: id.to_owned(),
    }
}

async fn shared_with_bob(env: &Env) -> i64 {
    env.notes(&[&["register", "page", "p"], &["index", "e", "p", "Zeppelin"]])
        .await;
    index(env).await;
    let by = acting(env, env.ada, "main");
    let both = ["read".to_owned(), "share".to_owned()];
    let bob = Grantee::User(env.bob);
    let ways = &env.capabilities.resources;
    ways.share(&by, "page", "p", bob, &both).await.unwrap().id
}

async fn bob_runs(env: &Env, steps: &[&[&str]]) -> Vec<String> {
    env.run(NOTES, env.bob, "main", steps).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_taken_back_in_a_transaction_is_gone_for_every_question_of_that_call() {
    let env = Env::new().await;
    let share = shared_with_bob(&env).await.to_string();
    let bob = env.bob.to_string();
    let questions: [&[&str]; 6] = [
        &["check", NOTES, "page", "p", "read"],
        &["accessible", "page", "read", "", "10"],
        &["seek", "zeppelin", "10"],
        &["newest", "zeppelin", "", "10"],
        &["sift", "zeppelin", "e"],
        &["notify", "shared", "p", "", bob.as_str()],
    ];
    let before = bob_runs(&env, &questions).await;
    let mut steps: Vec<&[&str]> = vec![&["begin"]];
    let revoke = ["revoke", share.as_str()];
    steps.push(&revoke);
    steps.extend(questions);
    steps.push(&["grants", "page", "p"]);
    steps.push(&["rollback"]);
    steps.extend(questions);

    let answers = bob_runs(&env, &steps).await;

    let (during, after) = answers[2..].split_at(questions.len() + 2);
    assert_eq!(during[0], "ok:false", "{answers:?}");
    assert_eq!(during[1], "ok:|", "{answers:?}");
    assert_eq!(during[2], "ok:", "{answers:?}");
    assert_eq!(during[3], "ok:|", "{answers:?}");
    assert!(
        !during[4].contains('e') || during[4] == before[4].replace("e", ""),
        "{answers:?}"
    );
    assert_eq!(during[5], "ok:0", "{answers:?}");
    assert_eq!(during[6], "err:denied:", "{answers:?}");
    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[1]);
    assert_eq!(after[2], before[2]);
    assert_eq!(after[3], before[3]);
    assert_eq!(after[4], before[4]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pending_revoke_changes_no_other_calls_answer_until_the_commit() {
    let env = Env::new().await;
    let share = shared_with_bob(&env).await;
    let by = acting(&env, env.bob, "main");
    let sql = env.sql.session(NOTES, "main", Mode::Write);
    let mut tx = PlatformTransaction::new(env.capabilities.clone(), by.clone(), sql);
    tx.begin().await.unwrap();
    tx.pend(Write::Revoke { share }).await.unwrap();
    let ways = &env.capabilities.resources;
    let p = page("p");

    let inside = tx.seen().check(&by, &p, "read").await.unwrap();
    let elsewhere = ways.check(&by, &p, "read").await.unwrap();
    tx.commit().await.unwrap();
    let committed = ways.check(&by, &p, "read").await.unwrap();

    assert_eq!((inside, elsewhere, committed), (false, true, false));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_call_registers_it_can_ask_about_index_and_tell_of() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    let steps: [&[&str]; 8] = [
        &["begin"],
        &["register", "page", "q"],
        &["grant", "page", "q", bob.as_str(), "read"],
        &["allowed", "page", "q", "read", bob.as_str()],
        &["people", "page", "q", "read", "", "10"],
        &["notify", "shared", "q", "", bob.as_str()],
        &["index", "n", "q", "Nimbus"],
        &["commit"],
    ];

    let answers = env.run(NOTES, env.ada, "main", &steps).await;
    index(&env).await;

    assert_eq!(answers[3], format!("ok:{bob}"), "{answers:?}");
    assert!(answers[4].contains(&bob), "{answers:?}");
    assert_eq!(answers[5], "ok:1", "{answers:?}");
    assert_eq!(answers[6], "ok:", "{answers:?}");
    assert_eq!(answers[7], "ok:", "{answers:?}");
    let found = bob_runs(&env, &[&["seek", "nimbus", "10"]]).await;
    assert!(found[0].starts_with("ok:n "), "{found:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pending_transfer_and_unregister_answer_as_after_the_commit() {
    let env = Env::new().await;
    shared_with_bob(&env).await;
    let bob = env.bob.to_string();
    let delete: &[&str] = &["check", NOTES, "page", "p", "delete"];
    let read: &[&str] = &["check", NOTES, "page", "p", "read"];

    let moved = env
        .run(
            NOTES,
            env.ada,
            "main",
            &[
                &["begin"],
                &["transfer", "page", "p", &bob],
                delete,
                &["rollback"],
                delete,
            ],
        )
        .await;
    let gone = env
        .run(
            NOTES,
            env.ada,
            "main",
            &[
                &["begin"],
                &["unregister", "page", "p"],
                read,
                &["commit"],
                read,
            ],
        )
        .await;

    assert_eq!(moved[2..], ["ok:false", "ok:", "ok:true"], "{moved:?}");
    assert_eq!(gone[2..], ["ok:false", "ok:", "ok:false"], "{gone:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guard_said_in_a_transaction_is_kept_with_its_commit_only() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "p"]]).await;
    let said: [&[&str]; 3] = [&["begin"], &["register", "list", "l"], &["guard", "l", "p"]];

    let back = [&said[..], &[&["rollback"][..]]].concat();
    let dropped = env.run(NOTES, env.ada, "main", &back).await;
    let none = pending::guarded_rooms(&env.cloud.db).await.unwrap();
    let on = [&said[..], &[&["commit"][..]]].concat();
    let kept = env.run(NOTES, env.ada, "main", &on).await;

    assert_eq!(dropped, ["ok:"; 4], "{dropped:?}");
    assert_eq!(kept, ["ok:"; 4], "{kept:?}");
    let one = pending::guarded_rooms(&env.cloud.db).await.unwrap();
    assert_eq!((none, one), (0, 1));
}
