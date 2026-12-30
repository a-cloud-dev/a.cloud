use std::time::Duration;

use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::haste::{hurried, lasts_longer};
use acloud_core::users::PasswordBy;
use acloud_core::users::deletion::Fate;
use sqlx::PgPool;

use crate::common::*;

const TEST: By<'static> = By::System("test");
const PATIENCE: Duration = Duration::from_secs(60);

async fn administrator_and(w: &World, name: &str) -> i64 {
    let admin = user(w, "root").await;
    w.cloud.users.set_admin(admin, true).await.unwrap();
    let id = user(w, name).await;
    let root = root_id(w, id).await;
    file(w, id, root, "held.txt", "content of two people").await;
    id
}

#[sqlx::test]
async fn erasing_a_person_ends_in_the_time_of_other_statements_and_then_deletes_nothing(
    db: PgPool,
) {
    let w = world(db);
    let leaver = administrator_and(&w, "leaver").await;
    let users = &w.cloud.users;
    users.remove(&TEST, leaver, Fate::Keep, 30).await.unwrap();
    lasts_longer(&w.db, "DELETE ON nodes").await.unwrap();

    let short = world(hurried(&w.db).await.unwrap());
    let erased = short.cloud.users.purge(&TEST, leaver).await;

    assert!(matches!(erased, Err(Error::Throttled)));
    assert_eq!(users.deletion_plan(leaver).await.unwrap().files, 1);
}

#[sqlx::test]
async fn erasing_a_team_folder_may_last_longer_than_other_statements(db: PgPool) {
    let w = world(db);
    let team = w.cloud.teams.create("Old", None).await.unwrap();
    w.cloud.teams.delete(team.id).await.unwrap();
    lasts_longer(&w.db, "DELETE ON nodes").await.unwrap();

    let short = world(hurried(&w.db).await.unwrap());
    short.cloud.teams.purge(team.id).await.unwrap();

    assert!(w.cloud.teams.find(team.id).await.is_err());
}

const HELD: &str = "CREATE FUNCTION held() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN PERFORM pg_advisory_xact_lock(-77); RETURN NULL; END $$;
    CREATE TRIGGER zz_held AFTER DELETE ON users FOR EACH STATEMENT EXECUTE FUNCTION held()";

async fn until_it_waits(db: &PgPool) {
    let waits = "SELECT EXISTS (SELECT FROM pg_locks l JOIN pg_database d ON d.oid = l.database
        WHERE d.datname = current_database() AND l.locktype = 'advisory' AND NOT l.granted)";
    while !sqlx::query_scalar::<_, bool>(waits)
        .fetch_one(db)
        .await
        .unwrap()
    {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn works_as_usual(w: &World, person: i64) {
    let root = root_id(w, person).await;
    let users = &w.cloud.users;
    users
        .verify_password("bob", "correct horse battery")
        .await
        .unwrap();
    dir(w, person, root, "mine").await;
    let same = file(w, person, root, "same.txt", "content of two people").await;
    w.cloud.files().trash(person, same.node.id).await.unwrap();
    w.cloud.files().purge(person, same.node.id).await.unwrap();
    let ends_every_access = PasswordBy::Owner { keep_apps: false };
    users
        .change_password(
            person,
            "another horse battery".to_owned(),
            ends_every_access,
        )
        .await
        .unwrap();
}

#[sqlx::test]
async fn others_sign_in_work_and_withdraw_access_while_a_person_is_erased(db: PgPool) {
    let w = world(db);
    let leaver = administrator_and(&w, "leaver").await;
    let bob = user(&w, "bob").await;
    let users = w.cloud.users.clone();
    users.remove(&TEST, leaver, Fate::Keep, 30).await.unwrap();
    sqlx::raw_sql(HELD).execute(&w.db).await.unwrap();
    let mut gate = w.db.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(-77)::text")
        .execute(&mut *gate)
        .await
        .unwrap();
    let erasing = tokio::spawn(async move { users.purge(&TEST, leaver).await });
    until_it_waits(&w.db).await;

    let went_on = tokio::time::timeout(PATIENCE, works_as_usual(&w, bob)).await;

    assert!(went_on.is_ok() && !erasing.is_finished());
    gate.rollback().await.unwrap();
    erasing.await.unwrap().unwrap();
}
