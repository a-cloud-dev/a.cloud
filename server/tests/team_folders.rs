#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_files::Permissions;
use laravel::testing::prelude::*;

async fn names_at_root(cloud: &Cloud, user_id: i64) -> Vec<String> {
    let root = cloud.files().root(user_id).await.expect("root");
    cloud
        .files()
        .children(user_id, root.node.id)
        .await
        .expect("children")
        .into_iter()
        .map(|entry| entry.name)
        .collect()
}

#[laravel::test(app = support::app)]
async fn team_folders_are_for_administrators_only(app: Application) {
    let member = support::member(&app, "mia", false).await;

    app.get("/admin/team-folders")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post("/admin/team-folders")
        .acting_as(&member)
        .with_session(crate::support::confirmed())
        .json(json!({"name": "Mine", "quotaBytes": null}))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn an_administrator_creates_a_team_folder_and_names_stay_unique(app: Application) {
    let admin = support::member(&app, "root", true).await;

    app.post("/admin/team-folders")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/team-folders")
        .json(json!({"name": "Marketing", "quotaBytes": 1000}))
        .await
        .assert_redirect_back();
    app.post("/admin/team-folders")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/team-folders")
        .form([("name", "marketing")])
        .await
        .assert_invalid(&["name"]);

    app.get("/admin/team-folders")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/TeamFolders")
        .equals("folders.0.name", "Marketing")
        .equals("folders.0.quotaBytes", 1000);
}

#[laravel::test(app = support::app)]
async fn group_roles_decide_who_gets_the_folder(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let ann = support::member(&app, "ann", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let group = acloud_core::testing::groups::create(&cloud, "staff")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&cloud, group.id, &[ann.user.id])
        .await
        .expect("members");
    let team = cloud.teams.create("Marketing", None).await.expect("team");

    app.put(format!("/admin/team-folders/{}/groups", team.id))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/team-folders")
        .json(json!({"groupId": group.id, "role": "editor"}))
        .await
        .assert_redirect_back();
    assert_eq!(names_at_root(&cloud, ann.user.id).await, ["Marketing"]);
    assert!(names_at_root(&cloud, bob.user.id).await.is_empty());
}

#[laravel::test(app = support::app)]
async fn unknown_roles_are_refused_and_removed_groups_lose_the_folder(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let ann = support::member(&app, "ann", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let group = acloud_core::testing::groups::create(&cloud, "staff")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&cloud, group.id, &[ann.user.id])
        .await
        .expect("members");
    let team = cloud.teams.create("Marketing", None).await.expect("team");
    cloud
        .teams
        .set_group(team.id, group.id, Permissions::EDITOR)
        .await
        .expect("role");

    app.put(format!("/admin/team-folders/{}/groups", team.id))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/team-folders")
        .form([
            ("groupId", group.id.to_string()),
            ("role", "owner".to_owned()),
        ])
        .await
        .assert_invalid(&["role"]);
    app.delete(format!(
        "/admin/team-folders/{}/groups/{}",
        team.id, group.id
    ))
    .acting_as(&admin)
    .with_session(crate::support::confirmed())
    .from("/admin/team-folders")
    .await
    .assert_redirect_back();
    assert!(names_at_root(&cloud, ann.user.id).await.is_empty());
}

#[laravel::test(app = support::app)]
async fn team_folders_can_be_deleted_restored_and_purged(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let team = cloud.teams.create("Old", None).await.expect("team");
    let url = format!("/admin/team-folders/{}", team.id);

    app.delete(format!("{url}/purge"))
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .await
        .assert_forbidden();
    for (verb, path) in [
        ("delete", ""),
        ("post", "/restore"),
        ("delete", ""),
        ("delete", "/purge"),
    ] {
        let request = match verb {
            "post" => app.post(format!("{url}{path}")),
            _ => app.delete(format!("{url}{path}")),
        };
        request
            .acting_as(&admin)
            .with_session(crate::support::confirmed())
            .from("/admin/team-folders")
            .await
            .assert_redirect_back();
    }
    assert!(cloud.teams.list().await.expect("teams").is_empty());
}

#[laravel::test(app = support::app)]
async fn the_groupfolders_api_is_for_administrators(app: Application) {
    let member = support::member(&app, "mia", false).await;
    let secret = support::app_password(&app, &member).await;

    app.get("/ocs/v2.php/apps/groupfolders/folders?format=json")
        .header("authorization", support::basic("mia", &secret))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn the_groupfolders_ocs_api_creates_and_configures_folders(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let secret = support::app_password(&app, &admin).await;
    let authorization = support::basic("root", &secret);
    let cloud = app.resolve::<Cloud>().await;
    acloud_core::testing::groups::create(&cloud, "Staff")
        .await
        .expect("group");
    let base = "/ocs/v2.php/apps/groupfolders/folders";

    let created = app
        .post(format!("{base}?format=json"))
        .header("authorization", &authorization)
        .form([("mountpoint", "Shared")])
        .await;
    created.assert_ok().assert_json(
        json!({"ocs": {"data": {"mount_point": "Shared", "quota": -3, "groups": {}}}}),
    );
    let id = created.json()["ocs"]["data"]["id"].as_i64().expect("id");
    for (path, field, value) in [
        ("groups", "group", "staff"),
        ("groups/Staff", "permissions", "31"),
        ("quota", "quota", "4096"),
        ("mountpoint", "mountpoint", "Renamed"),
    ] {
        app.post(format!("{base}/{id}/{path}?format=json"))
            .header("authorization", &authorization)
            .form([(field, value)])
            .await
            .assert_ok();
    }

    app.get(format!("{base}?format=json"))
        .header("authorization", &authorization)
        .await
        .assert_ok()
        .assert_json(json!({"ocs": {"data": {id.to_string(): {
            "mount_point": "Renamed", "quota": 4096, "groups": {"Staff": 31}
        }}}}));
}

#[laravel::test(app = support::app)]
async fn the_groupfolders_ocs_api_removes_groups_and_folders(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let secret = support::app_password(&app, &admin).await;
    let authorization = support::basic("root", &secret);
    let cloud = app.resolve::<Cloud>().await;
    let group = acloud_core::testing::groups::create(&cloud, "Staff")
        .await
        .expect("group");
    let team = cloud.teams.create("Shared", None).await.expect("team");
    cloud
        .teams
        .set_group(team.id, group.id, Permissions::EDITOR)
        .await
        .expect("role");
    let url = format!("/ocs/v2.php/apps/groupfolders/folders/{}", team.id);

    app.delete(format!("{url}/groups/Staff?format=json"))
        .header("authorization", &authorization)
        .await
        .assert_ok();
    app.get(format!("{url}?format=json"))
        .header("authorization", &authorization)
        .await
        .assert_ok()
        .assert_json(json!({"ocs": {"data": {"groups": {}}}}));
    app.delete(format!("{url}?format=json"))
        .header("authorization", &authorization)
        .await
        .assert_ok();
    app.get(format!("{url}?format=json"))
        .header("authorization", &authorization)
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn capabilities_announce_group_folders(app: Application) {
    let response = app.get("/ocs/v2.php/cloud/capabilities?format=json").await;
    response
        .assert_ok()
        .assert_json(json!({"ocs": {"data": {"capabilities": {
            "groupfolders": {"hasGroupFolders": true}
        }}}}));
}
