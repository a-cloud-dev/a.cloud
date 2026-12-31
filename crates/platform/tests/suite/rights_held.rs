use acloud_rights::Error as CapabilityError;
use acloud_rights::resources::{Grantee, Resource};

use crate::harness::{Env, NOTES};
use crate::lists::acting;

#[tokio::test(flavor = "multi_thread")]
async fn rights_changed_in_a_transaction_are_answered_inside_it_and_nowhere_else() {
    let env = Env::new().await;
    let by = acting(&env, env.ada, "main");
    let theirs = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;
    let asker = ways.asker(&by).await.unwrap();
    let read = ["read".to_owned()];
    let page = Resource {
        owner: NOTES.to_owned(),
        kind: "page".to_owned(),
        id: "p".to_owned(),
    };
    let asked = (&page, "read");
    let mut tx = ways.db().begin().await.unwrap();

    ways.register_on(&mut tx, &by, asker, ("page", "p"))
        .await
        .unwrap();
    let to = (Grantee::User(env.bob), &read[..]);
    ways.share_on(&mut tx, &by, asker, ("page", "p"), to)
        .await
        .unwrap();
    let inside = ways.check_on(&mut tx, &theirs, env.bob, asked).await;
    let outside = ways.check(&theirs, &page, "read").await;
    tx.rollback().await.unwrap();
    let after = ways.check(&theirs, &page, "read").await;

    assert!(inside.unwrap());
    assert!(!outside.unwrap());
    assert!(!after.unwrap());
    let again = ways.register(&by, "page", "p").await;
    assert!(
        !matches!(again, Err(CapabilityError::Conflict(_))),
        "{again:?}"
    );
}
