use acloud_base::Error;
use acloud_core::identity::{NewLoginSession, SsoSession, Step};
use acloud_core::security_overview::end_everyone_except;
use acloud_core::testing::aging::expire_sign_in_steps;
use sqlx::PgPool;

use crate::common::{user, world};

#[sqlx::test]
async fn a_begun_step_is_taken_once_also_by_two_at_the_same_time(db: PgPool) {
    let steps = world(db).cloud.identity.steps;
    let begun = steps.begin(Step::Provider, "here", None, &"held").await;
    begun.unwrap();

    let (first, second) = tokio::join!(
        steps.take::<String>(Step::Provider, "here"),
        steps.take::<String>(Step::Provider, "here")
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
    let begun = steps.begin(Step::PasskeySignIn, "here", None, &"held");
    begun.await.unwrap();

    let other = steps.take::<String>(Step::SecondFactor, "here").await;
    assert_eq!(other.unwrap(), None);
    let read = steps.read::<String>(Step::PasskeySignIn, "here").await;
    assert_eq!(read.unwrap().as_deref(), Some("held"));

    expire_sign_in_steps(&db).await.unwrap();
    let read = steps.read::<String>(Step::PasskeySignIn, "here").await;
    assert_eq!(read.unwrap(), None);
    let taken = steps.take::<String>(Step::PasskeySignIn, "here").await;
    assert_eq!(taken.unwrap(), None);
}

#[sqlx::test]
async fn a_step_belongs_to_one_session_and_follows_it_to_a_new_number(db: PgPool) {
    let steps = world(db).cloud.identity.steps;
    for held in ["first", "second"] {
        let begun = steps.begin(Step::ProviderLink, "before", None, &held);
        begun.await.unwrap();
    }
    let elsewhere = steps.read::<String>(Step::ProviderLink, "elsewhere").await;
    assert_eq!(elsewhere.unwrap(), None);

    let followed = steps.follow(Step::ProviderLink, "before", "after").await;
    followed.unwrap();
    let left = steps.read::<String>(Step::ProviderLink, "before").await;
    assert_eq!(left.unwrap(), None);
    let there = steps.take::<String>(Step::ProviderLink, "after").await;
    assert_eq!(there.unwrap().as_deref(), Some("second"));
}

#[sqlx::test]
async fn a_begun_sign_in_ends_with_the_sign_ins_of_the_person(db: PgPool) {
    let w = world(db);
    let steps = &w.cloud.identity.steps;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let of_ann = steps.begin(Step::SecondFactor, "ann", Some(ann), &1);
    of_ann.await.unwrap();
    let of_ben = steps.begin(Step::SecondFactor, "ben", Some(ben), &2);
    of_ben.await.unwrap();

    crate::second_factor::enrolled(&w, ann).await;

    let ended = steps.read::<i64>(Step::SecondFactor, "ann").await;
    assert_eq!(ended.unwrap(), None);
    let kept = steps.read::<i64>(Step::SecondFactor, "ben").await;
    assert_eq!(kept.unwrap(), Some(2));
}

fn at_a_provider(user_id: i64) -> NewLoginSession {
    NewLoginSession {
        user_id,
        method: "sso:one".to_owned(),
        ip: "198.51.100.7".to_owned(),
        user_agent: "A browser".to_owned(),
        sso: Some(SsoSession {
            provider_id: 1,
            issuer: "https://issuer.example".to_owned(),
            subject: "ann-there".to_owned(),
            provider_sid: None,
            id_token_sealed: None,
        }),
    }
}

fn remembered(user_id: i64) -> NewLoginSession {
    NewLoginSession {
        method: "session".to_owned(),
        sso: None,
        ..at_a_provider(user_id)
    }
}

#[sqlx::test]
async fn whoever_ends_sign_ins_ends_the_begun_ones_too(db: PgPool) {
    sqlx::query(
        "INSERT INTO oidc_providers (slug, label, issuer, client_id, created_at)
         VALUES ('one', 'One', 'https://issuer.example', 'acloud', 1)",
    )
    .execute(&db)
    .await
    .unwrap();
    let w = world(db.clone());
    let identity = &w.cloud.identity;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;

    for way in ["one", "others", "provider", "factors", "everyone"] {
        let kept = identity.sessions.create(at_a_provider(ann)).await.unwrap();
        let id = identity.sessions.touch(ann, &kept).await.unwrap().unwrap();
        let steps = &identity.steps;
        let begun = steps.begin(Step::ProviderLink, "ann", Some(ann), &1);
        begun.await.unwrap();
        let other = steps.begin(Step::ProviderLink, "ben", Some(ben), &2);
        other.await.unwrap();

        match way {
            "one" => identity.sessions.end(ann, id).await.unwrap(),
            "others" => drop(identity.sessions.end_others(ann, Some(id)).await.unwrap()),
            "provider" => {
                let ended = identity
                    .sessions
                    .end_for_subject("https://issuer.example", Some("ann-there"), None)
                    .await;
                assert_eq!(ended.unwrap(), 2);
            }
            "factors" => identity
                .factors
                .reset_all(&acloud_core::iam::By::System("test"), ann)
                .await
                .unwrap(),
            _ => drop(
                end_everyone_except(&db, &acloud_core::iam::By::System("test"), ben)
                    .await
                    .unwrap(),
            ),
        }

        let left = identity.steps.read::<i64>(Step::ProviderLink, "ann").await;
        assert_eq!(left.unwrap(), None, "{way}");
        let kept = identity.steps.read::<i64>(Step::ProviderLink, "ben").await;
        assert_eq!(kept.unwrap(), Some(2), "{way}");
    }
}

#[sqlx::test]
async fn a_remembered_sign_in_is_not_listed_after_all_others_were_ended(db: PgPool) {
    let w = world(db.clone());
    let ann = user(&w, "ann").await;
    w.cloud.users.set_remember_token(ann, "kept").await.unwrap();
    let sessions = w.cloud.identity.sessions.clone();
    sessions
        .create_remembered(remembered(ann), "kept")
        .await
        .unwrap();

    let mut ending = db.begin().await.unwrap();
    sqlx::query("UPDATE users SET remember_token = NULL WHERE id = $1")
        .bind(ann)
        .execute(&mut *ending)
        .await
        .unwrap();
    let late = tokio::spawn({
        let sessions = sessions.clone();
        async move { sessions.create_remembered(remembered(ann), "kept").await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(!late.is_finished());
    sqlx::query("DELETE FROM login_sessions WHERE user_id = $1")
        .bind(ann)
        .execute(&mut *ending)
        .await
        .unwrap();
    ending.commit().await.unwrap();

    assert!(matches!(late.await.unwrap(), Err(Error::Unauthorized)));
    assert!(sessions.list(ann).await.unwrap().is_empty());
}

#[sqlx::test]
async fn a_logout_at_the_provider_ends_the_sign_in_that_waits_for_the_second_factor(db: PgPool) {
    let w = world(db);
    let identity = &w.cloud.identity;
    let ann = user(&w, "ann").await;
    let waiting = |issuer: &str, subject: &str, sid: &str| {
        let sso = serde_json::json!({"issuer": issuer, "subject": subject, "provider_sid": sid});
        serde_json::json!({ "sso": sso })
    };
    let here = "https://issuer.example";
    let begun = ["one", "two", "three", "four", "five"];
    let contents = [
        waiting(here, "ann-there", "first"),
        waiting(here, "ann-there", "second"),
        waiting(here, "ben-there", "third"),
        waiting("https://other.example", "ann-there", "first"),
        serde_json::json!({"sso": null}),
    ];
    for (session, content) in begun.iter().zip(contents) {
        let step = identity
            .steps
            .begin(Step::SecondFactor, session, Some(ann), &content);
        step.await.unwrap();
    }
    let left = async || {
        let mut left = Vec::new();
        for session in begun {
            let step = identity
                .steps
                .read::<serde_json::Value>(Step::SecondFactor, session);
            left.push(step.await.unwrap().is_some());
        }
        left
    };

    let by_session = identity
        .sessions
        .end_for_subject(here, Some("ann-there"), Some("first"));
    assert_eq!(by_session.await.unwrap(), 0);
    assert_eq!(left().await, [false, true, true, true, true]);

    let by_subject = identity
        .sessions
        .end_for_subject(here, Some("ann-there"), None);
    by_subject.await.unwrap();
    assert_eq!(left().await, [false, false, true, true, true]);
}
