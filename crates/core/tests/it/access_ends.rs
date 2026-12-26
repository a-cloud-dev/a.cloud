use std::time::{Duration, Instant};

use acloud_base::Error;
use acloud_core::agents::{NewAgentToken, READ};
use acloud_core::identity::NewLoginSession;
use acloud_core::users::deletion::Fate;
use acloud_core::users::{PasswordBy, UserUpdate};
use sqlx::PgPool;

use crate::common::{World, dir, root_id, user, world};

const PASSWORD: &str = "correct horse battery";

struct Held {
    session: String,
    app_password: String,
    agent_key: String,
}

async fn held(w: &World, person: i64) -> Held {
    let new = NewLoginSession {
        user_id: person,
        method: "password".to_owned(),
        ip: "10.0.0.1".to_owned(),
        user_agent: "browser".to_owned(),
        sso: None,
    };
    let session = w.cloud.identity.sessions.create(new).await.unwrap();
    let (_, app_password) = w.cloud.tokens.issue(person, "phone").await.unwrap();
    let root = root_id(w, person).await;
    let folder = dir(w, person, root, "docs").await.node.id;
    let key = NewAgentToken {
        name: "claude".to_owned(),
        scopes: READ,
        folder_ids: vec![folder],
        apps: Vec::new(),
        days: 30,
    };
    let (_, agent_key) = w.cloud.agents.issue(person, key).await.unwrap();
    Held {
        session,
        app_password,
        agent_key,
    }
}

async fn standing(w: &World, person: i64, held: &Held) -> (bool, bool, bool) {
    let session = w.cloud.identity.sessions.stands(person, &held.session);
    let app = w
        .cloud
        .tokens
        .authenticate_app_token("ann", &held.app_password, "10.0.0.1");
    let agent = w.cloud.agents.authenticate(&held.agent_key);
    (
        session.await.unwrap(),
        app.await.is_ok(),
        agent.await.is_ok(),
    )
}

async fn administrator(w: &World) {
    let root = user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .unwrap();
}

fn disabled(is_disabled: bool) -> UserUpdate {
    UserUpdate {
        display_name: "Ann".to_owned(),
        email: None,
        is_admin: false,
        is_disabled,
        quota_bytes: None,
    }
}

#[sqlx::test]
async fn disabling_ends_everything_and_enabling_brings_nothing_back(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let ann = user(&w, "ann").await;
    let held = held(&w, ann).await;
    assert_eq!(standing(&w, ann, &held).await, (true, true, true));

    w.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), ann, &disabled(true))
        .await
        .unwrap();
    w.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), ann, &disabled(false))
        .await
        .unwrap();

    assert_eq!(standing(&w, ann, &held).await, (false, false, false));
}

#[sqlx::test]
async fn a_new_password_ends_the_sessions_and_a_reset_ends_everything(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let held = held(&w, ann).await;
    let users = &w.cloud.users;

    let kept = PasswordBy::Owner { keep_apps: true };
    users
        .change_password(ann, "another long password".to_owned(), kept)
        .await
        .unwrap();
    assert_eq!(standing(&w, ann, &held).await, (false, true, true));

    users
        .change_password(
            ann,
            PASSWORD.to_owned(),
            PasswordBy::Administrator(&acloud_core::iam::By::System("test")),
        )
        .await
        .unwrap();
    assert_eq!(standing(&w, ann, &held).await, (false, false, false));
}

#[sqlx::test]
async fn a_removed_account_keeps_no_way_in(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let ann = user(&w, "ann").await;
    let held = held(&w, ann).await;

    w.cloud
        .users
        .remove(&acloud_core::iam::By::System("test"), ann, Fate::Keep, 30)
        .await
        .unwrap();
    w.cloud
        .users
        .restore(&acloud_core::iam::By::System("test"), ann)
        .await
        .unwrap();

    assert_eq!(standing(&w, ann, &held).await, (false, false, false));
}

#[sqlx::test]
async fn single_sign_on_only_is_part_of_checking_a_password(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let ann = user(&w, "ann").await;
    let users = &w.cloud.users;
    w.cloud.identity.policy.set_sso_only(true).await.unwrap();

    for refused in [
        users.verify_password("ann", PASSWORD).await,
        users.verify_password_of(ann, PASSWORD).await,
    ] {
        assert!(matches!(refused, Err(Error::Unauthorized)));
    }
    assert!(users.verify_password("root", PASSWORD).await.is_ok());
}

#[sqlx::test]
async fn a_name_without_a_password_answers_no_faster_than_a_wrong_one(db: PgPool) {
    let w = world(db);
    user(&w, "ann").await;
    sqlx::query("UPDATE users SET password = '!' WHERE username = 'ann'")
        .execute(&w.db)
        .await
        .unwrap();

    for login in ["ann", "nobody"] {
        let asked = Instant::now();
        let refused = w.cloud.users.verify_password(login, PASSWORD).await;
        assert!(matches!(refused, Err(Error::Unauthorized)));
        assert!(asked.elapsed() > Duration::from_millis(50), "{login}");
    }
}
