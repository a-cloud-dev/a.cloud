use acloud_base::notices::{Notice, Which, mark_read, received};
use acloud_core::testing::notices::{tell, unread};

use crate::common::*;
use sqlx::PgPool;

async fn theme(w: &World, person: i64) -> String {
    let start = w.cloud.instance.start(Some(person), "").await;
    start.unwrap().theme
}

#[sqlx::test]
async fn the_theme_is_kept_per_person_and_checked(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;

    assert_eq!(theme(&w, ann).await, "system");
    w.cloud.home.set_theme(ann, "dark").await.unwrap();
    w.cloud.home.set_theme(ann, "light").await.unwrap();
    assert_eq!(theme(&w, ann).await, "light");
    assert_eq!(theme(&w, ben).await, "system");
    assert!(w.cloud.home.set_theme(ann, "neon").await.is_err());
}

async fn read(w: &World, person: i64, which: Which<'_>) {
    let mut tx = w.cloud.base.begin();
    mark_read(&mut tx, person, which).await.unwrap();
    tx.commit().await.unwrap();
}

#[sqlx::test]
async fn pushed_notifications_belong_to_one_person_and_are_read_by_id_or_app(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let push = |app: &'static str, title: &'static str| Notice {
        app,
        kind: "note",
        title,
        details: Default::default(),
        href: Some("/files"),
    };

    let first = tell(&w.cloud.base, ann, &push("files", "one"))
        .await
        .unwrap()
        .unwrap();
    tell(&w.cloud.base, ann, &push("files", "two"))
        .await
        .unwrap();
    tell(&w.cloud.base, ann, &push("mail", "three"))
        .await
        .unwrap();
    tell(&w.cloud.base, ben, &push("files", "private"))
        .await
        .unwrap();

    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 3);
    assert_eq!(
        received(
            &mut w.cloud.base.connection().await.expect("connection"),
            ben,
            10,
            None
        )
        .await
        .unwrap()
        .len(),
        1
    );

    read(&w, ben, Which::One(first)).await;
    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 3);

    read(&w, ann, Which::One(first)).await;
    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 2);
    read(&w, ann, Which::App("files")).await;
    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 1);
    read(&w, ann, Which::All).await;
    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 0);
    assert_eq!(unread(&w.cloud.base, ben).await.unwrap(), 1);

    let outside = Notice {
        href: Some("//evil.example"),
        ..push("files", "bad")
    };
    assert!(tell(&w.cloud.base, ann, &outside).await.is_err());
}

#[sqlx::test]
async fn a_muted_app_pushes_nothing_to_that_person_only(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let note = || Notice {
        app: "files",
        kind: "shared",
        title: "x",
        details: Default::default(),
        href: None,
    };

    assert!(
        w.cloud
            .notifications
            .enabled_apps(ann)
            .await
            .unwrap()
            .iter()
            .all(|(_, on)| *on)
    );
    w.cloud
        .notifications
        .set_enabled(ann, "files", false)
        .await
        .unwrap();
    tell(&w.cloud.base, ann, &note()).await.unwrap();
    tell(&w.cloud.base, ben, &note()).await.unwrap();
    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 0);
    assert_eq!(unread(&w.cloud.base, ben).await.unwrap(), 1);

    w.cloud
        .notifications
        .set_enabled(ann, "files", true)
        .await
        .unwrap();
    tell(&w.cloud.base, ann, &note()).await.unwrap();
    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 1);
    assert!(
        w.cloud
            .notifications
            .set_enabled(ann, "nonsense", false)
            .await
            .is_err()
    );
}

async fn install_chat(w: &World) {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
         VALUES ('chat', '1.0.0', 'component', '{}', 0, 0)",
    )
    .execute(&w.db)
    .await
    .unwrap();
}

#[sqlx::test]
async fn a_badge_signal_that_fails_keeps_the_notice(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    install_chat(&w).await;
    sqlx::query("ALTER TABLE suite_notifications RENAME COLUMN plugin_tenant TO moved")
        .execute(&w.db)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO suite_notifications (user_id, app, kind, title, created_at, moved)
         VALUES ($1, 'chat', 'note', 'One', 0, 'default')",
    )
    .bind(ann)
    .execute(&w.db)
    .await
    .unwrap();

    assert_eq!(unread(&w.cloud.base, ann).await.unwrap(), 1);
}

#[sqlx::test]
async fn a_notice_of_an_app_tells_its_person_to_count_again(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    install_chat(&w).await;
    let mut heard = w.cloud.news.follow(ann).await.unwrap();

    sqlx::query(
        "INSERT INTO suite_notifications (user_id, app, kind, title, created_at, plugin_tenant)
         VALUES ($1, 'chat', 'note', 'One', 0, 'default')",
    )
    .bind(ann)
    .execute(&w.db)
    .await
    .unwrap();

    let told = heard.wait_for(|now| now.badges.contains_key("chat"));
    let told = tokio::time::timeout(std::time::Duration::from_secs(5), told).await;
    assert!(told.is_ok_and(|one| one.is_ok()));
}

const MANY_NOTICES: &str = "INSERT INTO suite_notifications
    (user_id, app, kind, title, created_at, plugin_tenant, plugin_about)
    SELECT 1, 'projects', 'note', 'one of many', i, 'default',
        jsonb_build_array(jsonb_build_object('kind', 'projects.issue', 'id', i::text))
    FROM generate_series(1, 20000) i";
const WITHDRAWAL: &str = "EXPLAIN DELETE FROM suite_notifications
    WHERE app = 'projects' AND plugin_tenant = 'default'
      AND plugin_about @> jsonb_build_array('{\"kind\": \"projects.issue\", \"id\": \"7\"}'::jsonb)";

#[sqlx::test]
async fn a_withdrawn_notice_is_found_by_what_it_is_about(db: PgPool) {
    let mut c = db.acquire().await.unwrap();
    for statement in [
        "SET session_replication_role = replica",
        MANY_NOTICES,
        "ANALYZE suite_notifications",
    ] {
        sqlx::query(statement).execute(&mut *c).await.unwrap();
    }

    let plan: Vec<String> = sqlx::query_scalar(WITHDRAWAL)
        .fetch_all(&mut *c)
        .await
        .unwrap();

    let plan = plan.join("\n");
    assert!(plan.contains("suite_notifications_about"), "{plan}");
}
