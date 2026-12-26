use acloud_base::{Db, Error};
use acloud_people::By;
use acloud_people::groups::{GroupChange, Which, delete_groups, groups, save_groups};
use sqlx::PgPool;

const PERSON: &str = "INSERT INTO users (username, display_name, password, is_team, is_disabled, created_at) \
    VALUES ($1, $1, '!', $2, $2, 0) RETURNING id";

async fn person(db: &PgPool, name: &str, is_team: bool) -> acloud_base::Result<i64> {
    Ok(sqlx::query_scalar(PERSON)
        .bind(name)
        .bind(is_team)
        .fetch_one(db)
        .await?)
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_group_is_saved_with_name_and_members_in_one_change(pool: PgPool) {
    let ann = person(&pool, "ann", false).await.expect("ann");
    let team = person(&pool, "~team-a", true).await.expect("team");
    let db = Db::new(pool);
    let by = By::System("test");
    let members = [ann, team, 999];
    let new = GroupChange {
        id: None,
        name: Some(" Design "),
        members: Some(&members),
    };

    let mut tx = db.begin();
    let saved = save_groups(&mut tx, &by, &[new]).await.expect("saved");
    tx.commit().await.expect("commit");
    assert_eq!(
        (saved[0].name.as_str(), saved[0].member_count),
        ("Design", 1)
    );

    let renamed = GroupChange {
        id: Some(saved[0].id),
        name: Some("Print"),
        members: None,
    };
    let mut tx = db.begin();
    save_groups(&mut tx, &by, &[renamed])
        .await
        .expect("renamed");
    tx.commit().await.expect("commit");

    let mut c = db.connection().await.expect("connection");
    let own = groups(&mut c, Which::Of(ann)).await.expect("groups");
    assert_eq!((own[0].name.as_str(), own[0].member_count), ("Print", 1));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_taken_name_and_a_missing_group_change_nothing(pool: PgPool) {
    let db = Db::new(pool);
    let by = By::System("test");
    let new = GroupChange {
        name: Some("Design"),
        ..GroupChange::default()
    };
    let mut tx = db.begin();
    let saved = save_groups(&mut tx, &by, &[new]).await.expect("saved");
    tx.commit().await.expect("commit");

    let mut tx = db.begin();
    let again = save_groups(&mut tx, &by, &[new]).await;
    assert!(matches!(again, Err(Error::AlreadyExists(_))));
    drop(tx);
    let mut tx = db.begin();
    let gone = delete_groups(&mut tx, &by, &[saved[0].id, saved[0].id + 1]).await;
    assert!(matches!(gone, Err(Error::NotFound)));
    drop(tx);

    let mut c = db.connection().await.expect("connection");
    assert_eq!(groups(&mut c, Which::All).await.expect("groups").len(), 1);
}
