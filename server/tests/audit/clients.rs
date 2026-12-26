use acloud_core::Cloud;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::audit::events::events;
use crate::support;

const FOLDERS: &str = "/ocs/v2.php/apps/groupfolders/folders";

async fn change(app: &Application, authorization: &str, path: &str, field: [&str; 2]) -> i64 {
    let answer = app
        .post(format!("{FOLDERS}{path}?format=json"))
        .header("authorization", authorization)
        .form([(field[0], field[1])])
        .await;
    answer.assert_ok();
    answer.json()["ocs"]["data"]["id"]
        .as_i64()
        .unwrap_or_default()
}

#[laravel::test(app = support::app)]
async fn a_client_that_changes_team_folders_is_recorded_as_the_admin_page_is(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let secret = support::app_password(&app, &admin).await;
    let authorization = support::basic("root", &secret);
    let cloud = app.resolve::<Cloud>().await;
    acloud_core::testing::groups::create(&cloud, "Staff")
        .await
        .expect("group");

    let id = change(&app, &authorization, "", ["mountpoint", "Shared"]).await;
    for (path, field) in [
        ("groups", ["group", "Staff"]),
        ("groups/Staff", ["permissions", "31"]),
        ("quota", ["quota", "4096"]),
        ("mountpoint", ["mountpoint", "Renamed"]),
    ] {
        change(&app, &authorization, &format!("/{id}/{path}"), field).await;
    }
    for path in ["/groups/Staff", ""] {
        app.delete(format!("{FOLDERS}/{id}{path}?format=json"))
            .header("authorization", &authorization)
            .await
            .assert_ok();
    }

    let mut rows = events(&app, "admin.team_folder.").await;
    rows.reverse();
    let said: Vec<(&str, &str, Option<i64>)> = rows
        .iter()
        .map(|row| (row.action.as_str(), row.object_label.as_str(), row.actor_id))
        .collect();
    let (folder, by) = (id.to_string(), Some(admin.user.id));
    assert_eq!(
        said,
        [
            ("admin.team_folder.create", "Shared", by),
            ("admin.team_folder.access", &folder, by),
            ("admin.team_folder.access", &folder, by),
            ("admin.team_folder.update", &folder, by),
            ("admin.team_folder.update", "Renamed", by),
            ("admin.team_folder.access_remove", &folder, by),
            ("admin.team_folder.delete", &folder, by),
        ]
    );
}

#[laravel::test(app = support::app)]
async fn creating_and_revoking_the_access_of_an_agent_is_recorded(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud
        .files()
        .root(alice.user.id)
        .await
        .expect("root")
        .node
        .id;
    let folder = cloud
        .files()
        .create_dir(alice.user.id, root, "Reports")
        .await
        .expect("folder")
        .node
        .id;
    let confirmed = json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } });
    let created = app
        .post("/account/agents")
        .acting_as(&alice)
        .with_session(confirmed)
        .json(json!({"name": "Claude", "write": true, "folderIds": [folder], "days": 365}))
        .await;
    let id = created.json()["token"]["id"].as_i64().expect("id");
    app.delete(format!("/account/agents/{id}"))
        .acting_as(&alice)
        .await;

    let made = events(&app, "agent.access.create").await;
    assert_eq!((made.len(), made[0].actor_id), (1, Some(alice.user.id)));
    assert_eq!(made[0].object_label, "Claude");
    let ended = events(&app, "agent.access.revoke").await;
    assert_eq!((ended.len(), &ended[0].object_id), (1, &id.to_string()));
}

#[laravel::test(app = support::app)]
async fn both_addresses_of_the_login_of_a_client_are_recorded(app: Application) {
    support::member(&app, "root", true).await;
    for path in ["/index.php/login/v2/poll", "/login/v2/poll"] {
        app.post(format!("{path}?token=unknown"))
            .await
            .assert_not_found();
    }

    assert_eq!(events(&app, "app_password.create").await.len(), 2);
}
