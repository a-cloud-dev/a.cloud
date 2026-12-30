use acloud_core::users::import::parse;
use sqlx::PgPool;

use crate::common::*;

#[sqlx::test]
async fn the_import_previews_every_problem_before_it_creates_anything(db: PgPool) {
    let w = world(db);
    user(&w, "taken").await;
    acloud_core::testing::groups::create(&w.cloud, "Staff")
        .await
        .unwrap();
    let text = "username,displayName,email,groups,quotaGB,password\n\
                ann,Ann A,ann@example.org,staff,2,a-long-enough-password\n\
                taken,T,,,,\n\
                bad name,B,,,,\n\
                dup,D,not-an-email,nogroup,x,short\n\
                ann,Again,,,,\n";
    let rows = parse(text).unwrap();
    let preview = w
        .cloud
        .users
        .import(
            &acloud_core::iam::By::System("test"),
            rows.clone(),
            true,
            false,
        )
        .await
        .unwrap();
    assert!(preview.iter().all(|outcome| !outcome.created));
    let codes = |i: usize| {
        preview[i]
            .row
            .problems
            .iter()
            .map(|p| p.code)
            .collect::<Vec<_>>()
    };
    assert!(codes(0).is_empty());
    assert_eq!(codes(1), ["exists"]);
    assert_eq!(codes(2), ["invalid_username"]);
    assert_eq!(
        codes(3),
        [
            "invalid_quota",
            "invalid_email",
            "invalid_password",
            "unknown_group"
        ]
    );
    assert_eq!(codes(4), ["duplicate"]);
    assert_eq!(w.cloud.users.count().await.unwrap(), 1);

    let all_or_nothing = w
        .cloud
        .users
        .import(
            &acloud_core::iam::By::System("test"),
            rows.clone(),
            false,
            true,
        )
        .await
        .unwrap();
    assert!(all_or_nothing.iter().all(|outcome| !outcome.created));
    assert_eq!(w.cloud.users.count().await.unwrap(), 1);

    let done = w
        .cloud
        .users
        .import(&acloud_core::iam::By::System("test"), rows, false, false)
        .await
        .unwrap();
    assert!(done[0].created && done[0].generated_password.is_none());
    assert!(!done[1].created);
    assert_eq!(w.cloud.users.count().await.unwrap(), 2);
    let ann = w.cloud.users.find_by_username("ann").await.unwrap();
    assert_eq!(
        acloud_core::testing::groups::of_user(&w.cloud, ann.id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(ann.quota_bytes, Some(2_000_000_000));
}

#[sqlx::test]
async fn imported_people_without_a_password_get_a_generated_one_that_works(db: PgPool) {
    let w = world(db);
    let rows = parse("username\nnew.person\n").unwrap();
    let done = w
        .cloud
        .users
        .import(&acloud_core::iam::By::System("test"), rows, false, false)
        .await
        .unwrap();
    let password = done[0].generated_password.clone().unwrap();
    assert!(password.len() >= 16);
    w.cloud
        .users
        .verify_password("new.person", &password)
        .await
        .unwrap();
}

#[sqlx::test]
async fn an_import_that_breaks_off_tells_who_was_created_and_a_repeat_creates_the_rest(db: PgPool) {
    let w = world(db);
    let by = acloud_core::iam::By::System("test");
    let rows = parse("username\nann\ncut\ndan\n").unwrap();
    sqlx::raw_sql(
        "CREATE FUNCTION break_off() RETURNS trigger LANGUAGE plpgsql
         AS $$ BEGIN RAISE EXCEPTION 'the server broke off'; END $$;
         CREATE TRIGGER breaks_off BEFORE INSERT ON users FOR EACH ROW
         WHEN (new.username = 'cut') EXECUTE FUNCTION break_off()",
    )
    .execute(&w.db)
    .await
    .unwrap();

    let users = &w.cloud.users;
    let told = users.import(&by, rows.clone(), false, false).await.unwrap();

    let code = |at: usize| told[at].row.problems.first().map(|problem| problem.code);
    assert!(told[0].created);
    let password = told[0].generated_password.clone().unwrap();
    users.verify_password("ann", &password).await.unwrap();
    assert_eq!(
        [code(0), code(1), code(2)],
        [None, Some("failed"), Some("not_tried")]
    );
    assert!(!told[1].created && !told[2].created);

    sqlx::raw_sql("DROP TRIGGER breaks_off ON users")
        .execute(&w.db)
        .await
        .unwrap();
    let again = users.import(&by, rows, false, false).await.unwrap();

    assert_eq!(again[0].row.problems[0].code, "exists");
    assert!(again[1].created && again[2].created);
    users.verify_password("ann", &password).await.unwrap();
}
