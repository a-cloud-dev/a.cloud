use crate::support;
use laravel::testing::prelude::*;

async fn theme(cloud: &acloud_core::Cloud, person: i64) -> acloud_base::Result<String> {
    Ok(cloud.instance.start(Some(person), "").await?.theme)
}

#[laravel::test(app = support::app)]
async fn the_start_page_has_every_part_and_none_for_other_people(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let root = cloud.files().root(alice.user.id).await.expect("root");
    cloud
        .files()
        .create_dir(alice.user.id, root.node.id, "Work")
        .await
        .expect("folder");

    app.get("/home")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("home/Home")
        .has("home.waiting")
        .equals("home.startPage", "home")
        .missing("home.notes.0");
}

#[laravel::test(app = support::app)]
async fn administrators_get_the_backup_note_and_members_do_not(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "alice", false).await;

    app.get("/home")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("home.notes.0.kind", "backup_old")
        .equals("home.notes.0.details.days", "never");
    app.get("/home")
        .acting_as(&member)
        .await
        .assert_inertia()
        .missing("home.notes.0");
}

#[laravel::test(app = support::app)]
async fn the_front_door_follows_the_personal_start_page(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.get("/")
        .acting_as(&alice)
        .await
        .assert_redirect_to("/home");
    app.put("/account/start-page")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"page": "files"}))
        .await
        .assert_redirect_back();
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let alice = app::support::Account::from(
        cloud
            .users
            .credentials(alice.user.id)
            .await
            .expect("reload"),
    );
    app.get("/")
        .acting_as(&alice)
        .await
        .assert_redirect_to("/files");
    app.put("/account/start-page")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"page": "mail"}))
        .await
        .assert_unprocessable();
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test(app = support::app)]
async fn the_theme_is_saved_for_the_signed_in_person_only(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;

    app.put("/account/theme")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"theme": "dark"}))
        .await
        .assert_redirect_back();
    app.put("/account/theme")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"theme": "neon"}))
        .await
        .assert_unprocessable();
    assert_eq!(theme(&cloud, alice.user.id).await.expect("a theme"), "dark");
    assert_eq!(theme(&cloud, bob.user.id).await.expect("a theme"), "system");
}

#[laravel::test(app = support::app)]
async fn a_person_can_only_mark_their_own_notifications_read(app: Application) {
    use acloud_base::notices::Notice;
    use acloud_core::testing::notices::{tell, unread};

    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let note = |title| Notice {
        app: "files",
        kind: "note",
        title,
        details: Default::default(),
        href: Some("/files"),
    };
    let first = tell(&cloud.base, alice.user.id, &note("for alice"))
        .await
        .expect("push")
        .expect("told");

    app.post("/notifications/read")
        .acting_as(&bob)
        .from("/home")
        .json(json!({"id": format!("suite-{first}")}))
        .await
        .assert_redirect_back();
    assert_eq!(unread(&cloud.base, alice.user.id).await.expect("unread"), 1);

    app.post("/notifications/read")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"id": format!("suite-{first}")}))
        .await
        .assert_redirect_back();
    assert_eq!(unread(&cloud.base, alice.user.id).await.expect("unread"), 0);

    app.post("/notifications/read")
        .acting_as(&alice)
        .from("/home")
        .json(json!({"id": "bogus"}))
        .await
        .assert_unprocessable();
}

#[laravel::test(app = support::app)]
async fn notification_preferences_are_listed_and_saved_for_the_signed_in_person(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;

    app.get("/account/notifications")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("account/Notifications")
        .equals("apps.0.app", "files")
        .equals("apps.0.enabled", true);
    app.put("/account/notifications")
        .acting_as(&alice)
        .from("/account/notifications")
        .json(json!({"app": "files", "enabled": false}))
        .await
        .assert_redirect_back();
    app.put("/account/notifications")
        .acting_as(&alice)
        .from("/account/notifications")
        .json(json!({"app": "nonsense", "enabled": false}))
        .await
        .assert_unprocessable();

    let enabled = |user| {
        let cloud = cloud.clone();
        async move { cloud.notifications.enabled_apps(user).await.expect("apps") }
    };
    assert!(!enabled(alice.user.id).await[0].1);
    assert!(enabled(bob.user.id).await[0].1);
}
