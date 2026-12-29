use acloud_base::{Ctx, Error};
use acloud_core::iam::{By, Client};
use acloud_core::security_overview::{end_everyone_except, revoke_tokens_of};
use acloud_core::users::deletion::Fate;
use acloud_core::users::import::parse;
use acloud_core::users::{NewUser, PasswordBy, UserUpdate};
use acloud_people::invitations::{self, NewInvitation};
use sqlx::PgPool;

use crate::common::{World, user, world};
use crate::waiting::blocked;

type Tried = Vec<(&'static str, Result<(), Error>)>;

const TEST: By<'static> = By::System("test");

fn client() -> Client {
    Client {
        address: "10.0.0.1".to_owned(),
        agent: "test".to_owned(),
    }
}

fn person(w: &World, id: i64) -> By<'_> {
    By::Person(Ctx::person(id, &w.cloud.iam), client())
}

fn role(name: &str, is_admin: bool) -> UserUpdate {
    UserUpdate {
        display_name: name.to_owned(),
        email: None,
        is_admin,
        is_disabled: false,
        quota_bytes: None,
    }
}

fn newcomer(name: &str) -> NewUser {
    NewUser {
        username: name.to_owned(),
        display_name: name.to_owned(),
        email: None,
        password: "a long enough password".to_owned(),
        is_admin: true,
        quota_bytes: None,
    }
}

async fn administrator(w: &World, name: &str) -> i64 {
    let id = user(w, name).await;
    let users = &w.cloud.users;
    users.update(&TEST, id, &role(name, true)).await.unwrap();
    id
}

async fn is_administrator(w: &World, id: i64) -> bool {
    let found = w.cloud.users.find(id).await.unwrap();
    found.is_admin && !found.is_disabled
}

async fn trying_accounts(w: &World, by: &By<'_>, victim: i64) -> Tried {
    let users = &w.cloud.users;
    let rows = parse("username\nimported\n").unwrap();
    let password = "another long password".to_owned();
    vec![
        (
            "create",
            users.create(by, newcomer("second")).await.map(drop),
        ),
        (
            "update",
            users
                .update(by, victim, &role("victim", true))
                .await
                .map(drop),
        ),
        (
            "import",
            users.import(by, rows, false, false).await.map(drop),
        ),
        ("confirm_email", users.confirm_email(by, victim).await),
        (
            "reset_password",
            users
                .change_password(victim, password, PasswordBy::Administrator(by))
                .await
                .map(drop),
        ),
        (
            "reset_factors",
            w.cloud.identity.factors.reset_all(by, victim).await,
        ),
    ]
}

async fn trying_departures(w: &World, by: &By<'_>, victim: i64) -> Tried {
    let users = &w.cloud.users;
    vec![
        (
            "remove",
            users.remove(by, victim, Fate::Keep, 30).await.map(drop),
        ),
        ("restore", users.restore(by, victim).await.map(drop)),
        ("purge", users.purge(by, victim).await),
        ("delete", users.delete(by, victim).await),
    ]
}

async fn trying_sessions(w: &World, by: &By<'_>, victim: i64) -> Tried {
    let sessions = &w.cloud.identity.sessions;
    let invitation = NewInvitation {
        email: "new@example.test",
        display_name: "New",
        group_ids: &[],
        quota_bytes: None,
        valid_days: 7,
    };
    vec![
        ("end_session", sessions.end_of(by, victim, 1).await),
        (
            "end_sessions",
            sessions.end_others_of(by, victim).await.map(drop),
        ),
        (
            "end_everyone",
            end_everyone_except(&w.db, by, victim).await.map(drop),
        ),
        (
            "revoke_tokens",
            revoke_tokens_of(&w.db, by, victim).await.map(drop),
        ),
        ("invite", {
            let mut tx = w.cloud.base.begin();
            let made = invitations::invite(&mut tx, by, invitation).await;
            made.map(drop)
        }),
        ("revoke_invitation", {
            let mut tx = w.cloud.base.begin();
            invitations::revoke(&mut tx, by, &[1]).await
        }),
    ]
}

async fn refused(w: &World, who: &str, by: &By<'_>, victim: i64) {
    let before = w.cloud.users.count().await.unwrap();
    let mut tried = trying_accounts(w, by, victim).await;
    tried.extend(trying_departures(w, by, victim).await);
    tried.extend(trying_sessions(w, by, victim).await);
    for (door, outcome) in tried {
        assert!(
            matches!(outcome, Err(Error::Forbidden)),
            "{who} at {door}: {outcome:?}"
        );
    }
    assert_eq!(w.cloud.users.count().await.unwrap(), before, "{who}");
    let left = w.cloud.users.find(victim).await.unwrap();
    assert!(!left.is_admin && !left.is_disabled, "{who}");
}

#[sqlx::test]
async fn only_somebody_who_is_administrator_now_writes_the_account_of_a_person(db: PgPool) {
    let w = world(db);
    let root = administrator(&w, "root").await;
    let former = administrator(&w, "former").await;
    w.cloud
        .users
        .update(&TEST, former, &role("former", false))
        .await
        .unwrap();
    let member = user(&w, "member").await;
    let victim = user(&w, "victim").await;

    refused(&w, "a removed administrator", &person(&w, former), victim).await;
    refused(&w, "a member", &person(&w, member), victim).await;
    let agent = By::Person(Ctx::agent(root, None, &w.cloud.iam), client());
    refused(&w, "the agent of an administrator", &agent, victim).await;
    refused(&w, "somebody signing in", &By::SigningIn(client()), victim).await;

    let by = person(&w, root);
    for (door, outcome) in trying_accounts(&w, &by, victim).await {
        assert!(
            !matches!(outcome, Err(Error::Forbidden)),
            "an administrator at {door}: {outcome:?}"
        );
    }
}

#[sqlx::test]
async fn a_request_still_waiting_when_the_role_is_taken_does_not_give_it_back(db: PgPool) {
    let w = world(db);
    let _root = administrator(&w, "root").await;
    let former = administrator(&w, "former").await;
    let mut removal = w.db.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(-2)")
        .execute(&mut *removal)
        .await
        .unwrap();

    let restoring = role("former", true);
    let by = person(&w, former);
    let (outcome, ()) = tokio::join!(w.cloud.users.update(&by, former, &restoring), async {
        blocked(&w.db).await;
        sqlx::query("UPDATE users SET is_admin = FALSE WHERE id = $1")
            .bind(former)
            .execute(&mut *removal)
            .await
            .unwrap();
        removal.commit().await.unwrap();
    });

    assert!(matches!(outcome, Err(Error::Forbidden)), "{outcome:?}");
    assert!(!is_administrator(&w, former).await);
}

#[sqlx::test]
async fn of_two_administrators_demoting_each_other_at_once_one_stays(db: PgPool) {
    let w = world(db);
    let ada = administrator(&w, "ada").await;
    let ben = administrator(&w, "ben").await;
    let _third = administrator(&w, "third").await;
    let (by_ada, by_ben) = (person(&w, ada), person(&w, ben));
    let (no_ben, no_ada) = (role("ben", false), role("ada", false));

    let (first, second) = tokio::join!(
        w.cloud.users.update(&by_ada, ben, &no_ben),
        w.cloud.users.update(&by_ben, ada, &no_ada),
    );

    assert!(first.is_ok() != second.is_ok(), "{first:?} {second:?}");
    let refused = first.err().or(second.err());
    assert!(matches!(refused, Some(Error::Forbidden)), "{refused:?}");
    assert!(is_administrator(&w, ada).await != is_administrator(&w, ben).await);
}

#[sqlx::test]
async fn of_two_administrators_removing_each_other_at_once_one_stays(db: PgPool) {
    let w = world(db);
    let ada = administrator(&w, "ada").await;
    let ben = administrator(&w, "ben").await;
    let _third = administrator(&w, "third").await;
    let (by_ada, by_ben) = (person(&w, ada), person(&w, ben));

    let (first, second) = tokio::join!(
        w.cloud.users.remove(&by_ada, ben, Fate::Keep, 30),
        w.cloud.users.remove(&by_ben, ada, Fate::Keep, 30),
    );

    assert!(first.is_ok() != second.is_ok(), "{first:?} {second:?}");
    let refused = first.err().or(second.err());
    assert!(matches!(refused, Some(Error::Forbidden)), "{refused:?}");
    assert!(is_administrator(&w, ada).await != is_administrator(&w, ben).await);
}

#[sqlx::test]
async fn too_many_open_sign_ins_of_clients_push_out_the_oldest_never_the_new_one(db: PgPool) {
    let w = world(db);
    sqlx::query(
        "INSERT INTO login_flows (poll_hash, login_hash, client_name, expires_at) \
         SELECT sha256(('p' || g)::bytea), sha256(('l' || g)::bytea), 'c', 9999990000 + g FROM generate_series(1, 1000) g",
    )
    .execute(&w.db)
    .await
    .unwrap();

    let flow = w
        .cloud
        .tokens
        .start_flow("one more", "192.0.2.1")
        .await
        .unwrap();

    let client = w.cloud.tokens.flow_client(&flow.login_token).await.unwrap();
    let (open, oldest): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE login_hash = sha256('l1')) FROM login_flows",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    assert_eq!((client.as_str(), open, oldest), ("one more", 1000, 0));
}
