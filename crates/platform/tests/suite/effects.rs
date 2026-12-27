use acloud_core::testing::plugin_work::{fill_work, waiting_work};
use acloud_platform::{NewJob, PlatformTransaction};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};
use acloud_store::Mode;

use crate::drive::background;
use crate::harness::{Env, NOTES};

const LARGE: usize = 60_000;
const MANY: usize = 2500;

fn transaction(env: &Env) -> PlatformTransaction {
    let invocation = Invocation {
        principal: Principal::User(env.ada),
        ..background(env)
    };
    let sql = env
        .sql
        .session(&invocation.plugin, &invocation.tenant, Mode::Write);
    PlatformTransaction::new(env.capabilities.clone(), invocation, sql)
}

async fn enqueue(transaction: &mut PlatformTransaction, key: usize, size: usize) -> bool {
    let job = NewJob {
        name: "digest".into(),
        input: format!("\"{}\"", "x".repeat(size)),
        run_at: None,
        key: Some(key.to_string()),
    };
    limited(transaction.enqueue(job).await)
}

fn limited(done: CapabilityResult<()>) -> bool {
    match done {
        Ok(()) => false,
        Err(CapabilityError::Limit(_)) => true,
        Err(other) => panic!("{other:?}"),
    }
}

async fn fill(transaction: &mut PlatformTransaction) {
    for key in 0..17 {
        assert!(!enqueue(transaction, key, LARGE).await, "{key}");
    }
    assert!(enqueue(transaction, 17, LARGE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bytes_a_transaction_holds_follow_cancel_and_savepoints() {
    let env = Env::new().await;
    let mut transaction = transaction(&env);
    transaction.begin().await.unwrap();
    transaction.savepoint().await.unwrap();
    fill(&mut transaction).await;

    transaction.rollback_to_savepoint().await.unwrap();
    fill(&mut transaction).await;
    assert!(transaction.cancel("digest", "0").await.unwrap());
    assert!(!enqueue(&mut transaction, 17, LARGE).await);
    assert!(enqueue(&mut transaction, 18, LARGE).await);

    transaction.rollback().await.unwrap();
    transaction.begin().await.unwrap();
    fill(&mut transaction).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_queue_refuses_at_the_same_entry_inside_and_outside_a_transaction() {
    let env = Env::new().await;
    fill_work(&env.cloud.db, NOTES, 9_998).await.unwrap();
    let mut transaction = transaction(&env);

    transaction.begin().await.unwrap();
    assert!(!enqueue(&mut transaction, 1, 1).await);
    assert!(!enqueue(&mut transaction, 2, 1).await);
    assert!(enqueue(&mut transaction, 3, 1).await);
    transaction.commit().await.unwrap();

    assert!(enqueue(&mut transaction, 4, 1).await);
    assert_eq!(waiting_work(&env.cloud.db, NOTES).await.unwrap(), 10_000);
}

#[tokio::test(flavor = "multi_thread")]
async fn many_removals_are_written_outside_a_transaction_and_refused_inside_one() {
    let env = Env::new().await;
    let ids: Vec<String> = (0..MANY).map(|id| id.to_string()).collect();
    let mut transaction = transaction(&env);

    transaction.unindex(&ids).await.unwrap();
    let waiting = waiting_work(&env.cloud.db, NOTES).await.unwrap();
    assert_eq!(waiting, i64::try_from(MANY).unwrap());

    transaction.begin().await.unwrap();
    assert!(limited(transaction.unindex(&ids).await));
    transaction.rollback().await.unwrap();
    let about = vec![("page".to_owned(), "p".to_owned()); 1001];
    assert!(limited(transaction.changed_all(&about).await));
}
