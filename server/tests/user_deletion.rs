#![expect(clippy::expect_used)]

use crate::support;
use acloud_base::Ask;
use acloud_base::audit::Filter;
use acloud_base::audit::search;
use acloud_core::Cloud;
use acloud_core::users::deletion::Fate;
use app::support::Account;
use laravel::testing::prelude::*;

async fn leaver_with_a_file(app: &Application, username: &str) -> (i64, i64) {
    let leaver = support::member(app, username, false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(leaver.user.id).await.expect("root");
    let folder = cloud
        .files()
        .create_dir(leaver.user.id, root.node.id, "work")
        .await
        .expect("folder");
    (leaver.user.id, folder.node.id)
}

#[laravel::test(app = support::app)]
async fn the_plan_tells_the_administrator_what_will_happen(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;
    let (leaver, _) = leaver_with_a_file(&app, "leaver").await;

    app.get(format!("/admin/users/{leaver}/deletion"))
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.get(format!("/admin/users/{leaver}/deletion"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({"files": 0, "folders": 1, "links": 0, "retentionDays": 30}));
}

#[laravel::test(app = support::app)]
async fn deleting_keeps_the_account_listed_and_restorable(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let (leaver, folder) = leaver_with_a_file(&app, "leaver").await;
    let cloud = app.resolve::<Cloud>().await;

    app.delete(format!("/admin/users/{leaver}"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .json(json!({"mode": "keep", "targetId": null}))
        .await
        .assert_redirect_back();

    let page = app.get("/admin/users").acting_as(&admin).await;
    page.assert_ok()
        .assert_inertia()
        .equals("deleted.0.username", "leaver")
        .equals("users.0.username", "root");
    assert!(cloud.files().find(leaver, folder).await.is_ok());

    app.post(format!("/admin/users/{leaver}/restore"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .await
        .assert_redirect_back();
    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("deleted.0");
}

#[laravel::test(app = support::app)]
async fn files_can_go_to_a_person_and_a_target_is_required(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let heir = support::member(&app, "heir", false).await;
    let (leaver, folder) = leaver_with_a_file(&app, "leaver").await;
    let cloud = app.resolve::<Cloud>().await;

    app.delete(format!("/admin/users/{leaver}"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .json(json!({"mode": "user", "targetId": null}))
        .await
        .assert_unprocessable();
    app.delete(format!("/admin/users/{leaver}"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .json(json!({"mode": "user", "targetId": heir.user.id}))
        .await
        .assert_redirect_back();

    let moved = cloud
        .files()
        .find(heir.user.id, folder)
        .await
        .expect("moved");
    assert_eq!(moved.node.owner_id, heir.user.id);
    assert!(cloud.users.find(leaver).await.is_err());
}

#[laravel::test(app = support::app)]
async fn files_can_go_to_a_team_folder(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let team = cloud.teams.create("Archive", None).await.expect("team");
    let (second, second_folder) = leaver_with_a_file(&app, "second").await;
    app.delete(format!("/admin/users/{second}"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .json(json!({"mode": "team", "targetId": team.id}))
        .await
        .assert_redirect_back();
    let in_team = cloud
        .files()
        .children(team.account_id, team.node_id)
        .await
        .expect("team content");
    assert_eq!(in_team.len(), 1);
    assert!(
        cloud
            .files()
            .find(team.account_id, second_folder)
            .await
            .is_ok()
    );
}

#[laravel::test(app = support::app)]
async fn erasing_an_account_now_is_recorded_with_the_administrator(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let (leaver, _) = leaver_with_a_file(&app, "leaver").await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            leaver,
            Fate::Keep,
            30,
        )
        .await
        .expect("delete");

    app.delete(format!("/admin/users/{leaver}/purge"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/users")
        .await
        .assert_redirect_back();

    let filter = Filter {
        action: Some("admin.user.purge".to_owned()),
        ..Filter::default()
    };
    let entries = search(
        &mut cloud.base.connection().await.expect("connection"),
        &filter,
        &Ask::first(10),
    )
    .await
    .expect("audit")
    .items;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].actor_id, Some(admin.user.id));
    assert_eq!(entries[0].object_label, "leaver");
}

async fn closed(app: &Application, username: &str) -> i64 {
    let (leaver, _) = leaver_with_a_file(app, username).await;
    let cloud = app.resolve::<Cloud>().await;
    let by = acloud_core::iam::By::System("test");
    let kept = cloud.users.remove(&by, leaver, Fate::Keep, 30).await;
    kept.expect("closed");
    leaver
}

#[laravel::test(app = support::app)]
async fn an_account_on_its_way_out_shows_how_far_it_is_and_cannot_come_back(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let leaver = closed(&app, "leaver").await;
    let cloud = app.resolve::<Cloud>().await;
    let by = acloud_core::iam::By::System("test");
    let begun = cloud.users.begin_purge(&by, leaver, None).await;
    begun.expect("begun");

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("deleted.0.leaving.all", 1)
        .equals("deleted.0.leaving.done", 0)
        .equals("deleted.0.leaving.isStuck", false);
    app.post(format!("/admin/users/{leaver}/restore"))
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/users")
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("user", "account_being_deleted")]);

    app.tick("leaving").await.expect("steps");
    assert!(cloud.users.find(leaver).await.is_err());
}

#[laravel::test(app = support::app)]
async fn a_team_folder_on_its_way_out_shows_how_far_it_is(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let team = cloud.teams.create("Archive", None).await.expect("team");
    cloud.teams.delete(team.id).await.expect("deleted");
    let by = acloud_core::iam::By::System("test");
    let begun = cloud.teams.begin_purge(&by, team.id).await;
    begun.expect("begun");

    app.get("/admin/team-folders")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("folders.0.leaving.all", 1)
        .equals("folders.0.leaving.done", 0);
    app.post(format!("/admin/team-folders/{}/restore", team.id))
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/team-folders")
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("user", "account_being_deleted")]);
    app.delete(format!("/admin/team-folders/{}/purge", team.id))
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/team-folders")
        .await
        .assert_redirect_back();

    app.tick("leaving").await.expect("steps");
    assert!(cloud.teams.find(team.id).await.is_err());
}

#[laravel::test(app = support::app)]
async fn files_on_their_way_to_a_person_are_out_of_reach_for_them_by_every_address(
    app: Application,
) {
    let admin = support::member(&app, "root", true).await;
    let heir = support::member(&app, "heir", false).await;
    let (leaver, folder) = leaver_with_a_file(&app, "leaver").await;
    let cloud = app.resolve::<Cloud>().await;
    let by = acloud_core::iam::By::System("test");
    let fate = Fate::ToUser(heir.user.id);
    let begun = cloud.users.begin_hand_over(&by, leaver, fate).await;
    begun.expect("begun");
    let first = cloud.users.steps().step(Some(leaver)).await;
    first.expect("a step");

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("deleted.0.leaving.receiver.mode", "user")
        .equals("deleted.0.leaving.receiver.name", "heir")
        .equals("deleted.0.leaving.receiver.isGone", false)
        .equals("deleted.0.leaving.done", 1);
    nothing_opens(&app, &heir, folder).await;
    let secret = support::app_password(&app, &heir).await;
    app.post("/ocs/v2.php/apps/files_sharing/api/v1/shares")
        .header("authorization", support::basic("heir", &secret))
        .header("ocs-apirequest", "true")
        .form([
            ("path", "/Files of leaver (leaver)/work"),
            ("shareType", "3"),
        ])
        .await
        .assert_not_found();
    app.delete(format!("/admin/users/{}", heir.user.id))
        .acting_as(&admin)
        .with_session(support::confirmed())
        .from("/admin/users")
        .json(json!({"mode": "keep", "targetId": null}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "account_receives_files");

    app.tick("leaving").await.expect("steps");
    app.get(format!("/files/{folder}"))
        .acting_as(&heir)
        .await
        .assert_ok();
}

async fn nothing_opens(app: &Application, person: &Account, folder: i64) {
    let addresses = [
        format!("/files/{folder}"),
        format!("/files/{folder}/activity"),
        format!("/files/{folder}/comments"),
        format!("/files/{folder}/versions"),
        format!("/files/{folder}/shares"),
        format!("/files/folders/{folder}"),
        format!("/files/folders/{folder}/children"),
    ];
    for address in addresses {
        app.get(address).acting_as(person).await.assert_not_found();
    }
}
