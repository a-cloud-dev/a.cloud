use crate::common::*;
use sqlx::PgPool;

#[sqlx::test]
async fn the_theme_is_kept_per_person_and_checked(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;

    assert_eq!(w.cloud.home.theme(ann).await.unwrap(), "system");
    w.cloud.home.set_theme(ann, "dark").await.unwrap();
    w.cloud.home.set_theme(ann, "light").await.unwrap();
    assert_eq!(w.cloud.home.theme(ann).await.unwrap(), "light");
    assert_eq!(w.cloud.home.theme(ben).await.unwrap(), "system");
    assert!(w.cloud.home.set_theme(ann, "neon").await.is_err());
}

#[sqlx::test]
async fn pushed_notifications_belong_to_one_person_and_are_read_by_id_or_app(db: PgPool) {
    use acloud_core::notifications::NewNotification;

    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let push = |app: &'static str, title: &'static str| NewNotification {
        app,
        kind: "note",
        title,
        details: Default::default(),
        href: Some("/files"),
    };

    let first = w
        .cloud
        .notifications
        .push(ann, push("files", "one"))
        .await
        .unwrap();
    w.cloud
        .notifications
        .push(ann, push("files", "two"))
        .await
        .unwrap();
    w.cloud
        .notifications
        .push(ann, push("mail", "three"))
        .await
        .unwrap();
    w.cloud
        .notifications
        .push(ben, push("files", "private"))
        .await
        .unwrap();

    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 3);
    assert_eq!(
        w.cloud
            .notifications
            .list(ben, 10, None)
            .await
            .unwrap()
            .len(),
        1
    );

    w.cloud
        .notifications
        .mark_read(ben, Some(first), None)
        .await
        .unwrap();
    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 3);

    w.cloud
        .notifications
        .mark_read(ann, Some(first), None)
        .await
        .unwrap();
    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 2);
    w.cloud
        .notifications
        .mark_read(ann, None, Some("files"))
        .await
        .unwrap();
    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 1);
    w.cloud
        .notifications
        .mark_read(ann, None, None)
        .await
        .unwrap();
    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 0);
    assert_eq!(w.cloud.notifications.unread(ben).await.unwrap(), 1);

    let outside = NewNotification {
        href: Some("//evil.example"),
        ..push("files", "bad")
    };
    assert!(w.cloud.notifications.push(ann, outside).await.is_err());
}

#[sqlx::test]
async fn a_muted_app_pushes_nothing_to_that_person_only(db: PgPool) {
    use acloud_core::notifications::NewNotification;

    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let note = || NewNotification {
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
    w.cloud.notifications.push(ann, note()).await.unwrap();
    w.cloud.notifications.push(ben, note()).await.unwrap();
    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 0);
    assert_eq!(w.cloud.notifications.unread(ben).await.unwrap(), 1);

    w.cloud
        .notifications
        .set_enabled(ann, "files", true)
        .await
        .unwrap();
    w.cloud.notifications.push(ann, note()).await.unwrap();
    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 1);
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

    assert_eq!(w.cloud.notifications.unread(ann).await.unwrap(), 1);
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
