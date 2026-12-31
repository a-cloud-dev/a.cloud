use acloud_core::testing::holds::audit_details;

use crate::harness::{Env, NOTES, SCOPE};

#[tokio::test(flavor = "multi_thread")]
async fn one_call_shares_a_thing_with_many_at_once_or_with_nobody() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob.to_string());
    let carol = crate::harness::user(&env.cloud, "carol", "Carol", false).await;
    let carol = carol.to_string();
    let to_bob = format!("{bob}=read");
    let to_carol = format!("{carol}=read,share");
    let steps: &[&[&str]] = &[
        &["register", "page", "p"],
        &["grant-many", "page", "p", &to_bob, "999999=read"],
        &["grants", "page", "p"],
        &["grant-many", "page", "p", &to_bob, &to_carol],
    ];

    let said = env.run(NOTES, ada, SCOPE, steps).await;

    assert!(said[1].starts_with("err:invalid"), "{said:?}");
    assert_eq!(said[2], "ok:", "{said:?}");
    assert_eq!(said[3], "ok:2", "{said:?}");
    let check: &[&str] = &["check", NOTES, "page", "p", "read"];
    assert_eq!(env.run(NOTES, env.bob, SCOPE, &[check]).await, ["ok:true"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn many_shares_of_a_transaction_come_with_its_commit_and_each_is_audited() {
    let env = Env::new().await;
    let ada = env.ada;
    let to_bob = format!("{}=read", env.bob);
    let share: &[&str] = &["grant-many", "page", "p", &to_bob, "everyone=read"];
    env.run(NOTES, ada, SCOPE, &[&["register", "page", "p"]])
        .await;
    let check: &[&str] = &["check", NOTES, "page", "p", "read"];

    let back: &[&[&str]] = &[&["begin"], share, &["rollback"]];
    let back = env.run(NOTES, ada, SCOPE, back).await;
    assert_eq!(back[1], "ok:2", "{back:?}");
    assert_eq!(env.run(NOTES, env.bob, SCOPE, &[check]).await, ["ok:false"]);

    let on: &[&[&str]] = &[&["begin"], share, &["commit"]];
    let on = env.run(NOTES, ada, SCOPE, on).await;
    assert_eq!(on, ["ok:", "ok:2", "ok:"]);
    assert_eq!(env.run(NOTES, env.bob, SCOPE, &[check]).await, ["ok:true"]);
    let audited = audit_details(&env.cloud.db, "component.share")
        .await
        .unwrap();
    assert_eq!(audited.len(), 2, "{audited:?}");
}
