use acloud_core::iam::By;
use acloud_core::identity::{NewLoginSession, mark_of};
use acloud_core::users::deletion::Fate;
use acloud_core::users::{PasswordBy, UserUpdate};
use sqlx::PgPool;

use crate::common::{World, user, world};

const TEST: By<'static> = By::System("test");
const DAY: i64 = 86_400;
const ISSUER: &str = "https://id.test";

async fn signed_in(w: &World, person: i64) -> String {
    let new = NewLoginSession {
        user_id: person,
        method: "password".to_owned(),
        ip: "10.0.0.1".to_owned(),
        user_agent: "browser".to_owned(),
        sso: None,
    };
    let token = w.cloud.identity.sessions.create(new).await.unwrap();
    sqlx::query("UPDATE login_sessions SET issuer = $1")
        .bind(ISSUER)
        .execute(&w.db)
        .await
        .unwrap();
    token
}

async fn is_ended(w: &World, token: &str) -> bool {
    let mark = mark_of(token);
    let asked = [mark.clone(), "f".repeat(64), "no mark".to_owned()];
    let ended = w.cloud.identity.sessions.ended(&asked).await.unwrap();
    assert!(ended.iter().all(|one| *one == mark));
    !ended.is_empty()
}

async fn session_of(w: &World, person: i64) -> i64 {
    w.cloud.identity.sessions.list(person).await.unwrap()[0].id
}

async fn ann(w: &World) -> i64 {
    user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE")
        .execute(&w.db)
        .await
        .unwrap();
    user(w, "ann").await
}

#[sqlx::test]
async fn what_a_person_ends_is_said_and_nothing_else_of_theirs(db: PgPool) {
    let w = world(db);
    let ann = ann(&w).await;
    let sessions = &w.cloud.identity.sessions;

    let here = signed_in(&w, ann).await;
    let kept = session_of(&w, ann).await;
    let beside = signed_in(&w, ann).await;
    assert_eq!(sessions.end_others(ann, Some(kept)).await.unwrap(), 1);
    assert!(is_ended(&w, &beside).await && !is_ended(&w, &here).await);

    sessions.end(ann, kept).await.unwrap();
    assert!(is_ended(&w, &here).await);

    let left = signed_in(&w, ann).await;
    assert!(sessions.take(ann, &left).await.unwrap().is_some());
    assert!(is_ended(&w, &left).await);
}

#[sqlx::test]
async fn a_sign_in_that_goes_for_another_reason_is_not_called_ended(db: PgPool) {
    let w = world(db);
    let ann = ann(&w).await;
    let sessions = &w.cloud.identity.sessions;
    let users = &w.cloud.users;
    let update = |is_admin, is_disabled| UserUpdate {
        display_name: "Ann".to_owned(),
        email: None,
        is_admin,
        is_disabled,
        quota_bytes: None,
    };

    for reason in [
        "own password",
        "set password",
        "disabled",
        "role",
        "factors",
        "one by an administrator",
        "all by an administrator",
        "everyone",
        "provider",
        "idle",
        "backup",
    ] {
        users
            .update(&TEST, ann, &update(true, false))
            .await
            .unwrap();
        let token = signed_in(&w, ann).await;
        let password = format!("another long password {reason}");
        match reason {
            "own password" => {
                let owner = PasswordBy::Owner { keep_apps: false };
                users.change_password(ann, password, owner).await.unwrap();
            }
            "set password" => {
                let by = PasswordBy::Administrator(&TEST);
                users.change_password(ann, password, by).await.unwrap();
            }
            "disabled" => drop(users.update(&TEST, ann, &update(true, true)).await.unwrap()),
            "role" => drop(
                users
                    .update(&TEST, ann, &update(false, false))
                    .await
                    .unwrap(),
            ),
            "factors" => {
                let factors = &w.cloud.identity.factors;
                factors.reset_all(&TEST, ann).await.unwrap();
            }
            "one by an administrator" => {
                let id = session_of(&w, ann).await;
                sessions.end_of(&TEST, ann, id).await.unwrap();
            }
            "all by an administrator" => drop(sessions.end_others_of(&TEST, ann).await.unwrap()),
            "everyone" => {
                let ended = acloud_core::security_overview::end_everyone_except(&w.db, &TEST, 0);
                ended.await.unwrap();
            }
            "provider" => drop(sessions.end_for_subject(ISSUER, None, None).await.unwrap()),
            "idle" => {
                sqlx::query("UPDATE login_sessions SET last_seen_at = last_seen_at - $1")
                    .bind(31 * DAY)
                    .execute(&w.db)
                    .await
                    .unwrap();
                assert_eq!(sessions.prune_idle().await.unwrap(), 1);
            }
            _ => drop(
                sqlx::query("DELETE FROM login_sessions")
                    .execute(&w.db)
                    .await
                    .unwrap(),
            ),
        }
        assert!(!sessions.stands(ann, &token).await.unwrap(), "{reason}");
        assert!(!is_ended(&w, &token).await, "{reason}");
    }
}

#[sqlx::test]
async fn an_account_that_is_erased_ends_its_sign_ins_and_one_that_can_come_back_does_not(
    db: PgPool,
) {
    let w = world(db);
    let ann = ann(&w).await;
    let users = &w.cloud.users;
    let token = signed_in(&w, ann).await;

    users.remove(&TEST, ann, Fate::Keep, 30).await.unwrap();
    assert!(!is_ended(&w, &token).await);
    users.restore(&TEST, ann).await.unwrap();
    let again = signed_in(&w, ann).await;
    assert!(!is_ended(&w, &token).await);

    w.cloud
        .identity
        .sessions
        .end_others_of(&TEST, ann)
        .await
        .unwrap();
    assert!(!is_ended(&w, &again).await);
    let last = signed_in(&w, ann).await;

    acloud_core::testing::leaving::remove_and_erase(users, ann)
        .await
        .unwrap();
    assert!(is_ended(&w, &last).await);
    assert!(is_ended(&w, &token).await && is_ended(&w, &again).await);
}

#[sqlx::test]
async fn an_ending_is_remembered_beyond_the_sign_in_and_then_forgotten(db: PgPool) {
    let w = world(db);
    let ann = ann(&w).await;
    let sessions = &w.cloud.identity.sessions;
    let token = signed_in(&w, ann).await;
    sessions.take(ann, &token).await.unwrap();
    let pass = async |days: i64| {
        sqlx::query("UPDATE ended_sign_ins SET ended_at = ended_at - $1")
            .bind(days * DAY)
            .execute(&w.db)
            .await
            .unwrap();
        sessions.prune_ended().await.unwrap()
    };

    assert_eq!(pass(399).await, 0);
    assert!(is_ended(&w, &token).await);
    assert_eq!(pass(2).await, 1);
    assert!(!is_ended(&w, &token).await);
}
