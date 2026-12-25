use acloud_core::identity::Step;
use acloud_core::testing::aging::expire_sign_in_steps;
use sqlx::PgPool;

use crate::common::{user, world};

#[sqlx::test]
async fn a_begun_step_is_taken_once_also_by_two_at_the_same_time(db: PgPool) {
    let steps = world(db).cloud.identity.steps;
    let token = steps.begin(Step::Provider, None, &"held").await.unwrap();

    let (first, second) = tokio::join!(
        steps.take::<String>(Step::Provider, &token),
        steps.take::<String>(Step::Provider, &token)
    );

    let taken: Vec<String> = [first.unwrap(), second.unwrap()]
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(taken, ["held"]);
}

#[sqlx::test]
async fn a_begun_step_ends_by_itself_and_is_never_taken_as_another(db: PgPool) {
    let steps = world(db.clone()).cloud.identity.steps;
    let token = steps
        .begin(Step::PasskeyAnswer, None, &"held")
        .await
        .unwrap();

    let other = steps.take::<String>(Step::SecondFactor, &token).await;
    assert_eq!(other.unwrap(), None);
    let read = steps.read::<String>(Step::PasskeyAnswer, &token).await;
    assert_eq!(read.unwrap().as_deref(), Some("held"));

    expire_sign_in_steps(&db).await.unwrap();
    let read = steps.read::<String>(Step::PasskeyAnswer, &token).await;
    assert_eq!(read.unwrap(), None);
    let taken = steps.take::<String>(Step::PasskeyAnswer, &token).await;
    assert_eq!(taken.unwrap(), None);
}

#[sqlx::test]
async fn a_begun_sign_in_ends_with_the_sign_ins_of_the_person(db: PgPool) {
    let w = world(db);
    let steps = &w.cloud.identity.steps;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let of_ann = steps
        .begin(Step::SecondFactor, Some(ann), &1)
        .await
        .unwrap();
    let of_ben = steps
        .begin(Step::SecondFactor, Some(ben), &2)
        .await
        .unwrap();

    crate::second_factor::enrolled(&w, ann).await;

    let ended = steps.read::<i64>(Step::SecondFactor, &of_ann).await;
    assert_eq!(ended.unwrap(), None);
    let kept = steps.read::<i64>(Step::SecondFactor, &of_ben).await;
    assert_eq!(kept.unwrap(), Some(2));
}
