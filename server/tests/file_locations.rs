#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, Kind, Principal, Resource, RuleFields};
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Share, Terms};
use laravel::testing::prelude::*;
use serde_json::Value;

async fn folder(cloud: &Cloud, person: i64, below: Option<i64>, names: &[&str]) -> i64 {
    let mut at = match below {
        Some(below) => below,
        None => cloud.files().root(person).await.expect("root").node.id,
    };
    for name in names {
        at = cloud
            .files()
            .create_dir(person, at, name)
            .await
            .expect("folder")
            .node
            .id;
    }
    at
}

async fn file(cloud: &Cloud, person: i64, below: i64, name: &str) -> i64 {
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from("x"))]);
    let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
    let put = acloud_core::testing::filing::Put::new(below, name, blob);
    cloud
        .files()
        .put(person, put)
        .await
        .expect("file")
        .entry
        .node
        .id
}

async fn share(cloud: &Cloud, owner: i64, node: i64, with: i64) -> Share {
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    cloud
        .shares()
        .create(owner, node, Grantee::Person(with), terms)
        .await
        .expect("share")
}

async fn located(app: &Application, account: &app::support::Account, ids: &[i64]) -> Value {
    let ids: Vec<String> = ids.iter().map(i64::to_string).collect();
    let response = app
        .get(format!("/files/locations?ids={}", ids.join(",")))
        .acting_as(account)
        .header("accept", "application/json")
        .await;
    response.assert_ok();
    response.json().clone()
}

fn at(id: i64, top: &str, folders: &[&str]) -> Value {
    serde_json::json!({ "id": id, "top": top, "folders": folders })
}

#[laravel::test(app = support::app)]
async fn my_own_files_say_their_folders_in_the_order_asked(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let me = alice.user.id;
    let cloud = app.resolve::<Cloud>().await;
    let deep = folder(&cloud, me, None, &["Projects", "2026"]).await;
    let contract = file(&cloud, me, deep, "Contract.docx").await;
    let root = folder(&cloud, me, None, &[]).await;
    let loose = file(&cloud, me, root, "loose.txt").await;
    let gone = file(&cloud, me, deep, "gone.txt").await;
    let in_gone_folder = folder(&cloud, me, None, &["Old"]).await;
    let below_gone = file(&cloud, me, in_gone_folder, "old.txt").await;
    cloud.files().trash(me, gone).await.expect("trash");
    cloud
        .files()
        .trash(me, in_gone_folder)
        .await
        .expect("trash");

    let asked = [loose, 999_999, contract, gone, below_gone, loose];
    let found = located(&app, &alice, &asked).await;

    assert_eq!(
        found,
        serde_json::json!([
            at(loose, "own", &[]),
            at(contract, "own", &["Projects", "2026"])
        ])
    );
}

#[laravel::test(app = support::app)]
async fn a_shared_file_never_names_what_lies_above_the_share(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let owner = alice.user.id;
    let therapy = folder(&cloud, owner, None, &["Medical", "Therapy"]).await;
    let alone = file(&cloud, owner, therapy, "note.txt").await;
    let client = folder(&cloud, owner, None, &["Private", "Client"]).await;
    let drafts = folder(&cloud, owner, Some(client), &["Drafts"]).await;
    let below = file(&cloud, owner, drafts, "offer.txt").await;
    share(&cloud, owner, alone, bob.user.id).await;
    share(&cloud, owner, client, bob.user.id).await;

    let found = located(&app, &bob, &[alone, below, client]).await;

    assert_eq!(
        found,
        serde_json::json!([
            at(alone, "shared", &[]),
            at(below, "shared", &["Client", "Drafts"]),
            at(client, "shared", &[])
        ])
    );
    let told = found.to_string();
    for hidden in ["Medical", "Therapy", "Private"] {
        assert!(!told.contains(hidden), "{told}");
    }
}

#[laravel::test(app = support::app)]
async fn without_a_right_or_after_losing_it_nothing_is_said(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let eve = support::member(&app, "eve", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let owner = alice.user.id;
    let client = folder(&cloud, owner, None, &["Client"]).await;
    let offer = file(&cloud, owner, client, "offer.txt").await;
    let given = share(&cloud, owner, client, bob.user.id).await;

    assert_eq!(located(&app, &eve, &[offer]).await, serde_json::json!([]));
    cloud
        .shares()
        .delete(owner, given.id)
        .await
        .expect("unshare");
    assert_eq!(located(&app, &bob, &[offer]).await, serde_json::json!([]));
}

#[laravel::test(app = support::app)]
async fn no_rule_can_hide_one_folder(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let one = folder(&cloud, admin.user.id, None, &["Internal"]).await;
    let rule = RuleFields {
        name: "No reading".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(Principal::User(admin.user.id)),
        scope: Some(Resource {
            kind: Kind::Node,
            id: one,
        }),
        condition: Condition::Always,
        enabled: true,
    };

    let by = cloud.by(admin.user.id);
    assert!(cloud.iam.create_rule(&by, &rule).await.is_err());
}

#[laravel::test(app = support::app)]
async fn a_middle_folder_is_not_named_to_whom_only_the_file_stays(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let owner = alice.user.id;
    let client = folder(&cloud, owner, None, &["Client"]).await;
    let internal = folder(&cloud, owner, Some(client), &["Internal"]).await;
    let offer = file(&cloud, owner, internal, "offer.txt").await;
    let above = share(&cloud, owner, client, bob.user.id).await;
    share(&cloud, owner, offer, bob.user.id).await;
    let alone = serde_json::json!([at(offer, "shared", &[])]);

    assert_eq!(located(&app, &bob, &[offer]).await, alone);
    cloud
        .shares()
        .delete(owner, above.id)
        .await
        .expect("unshare");
    assert_eq!(located(&app, &bob, &[offer, internal]).await, alone);
}

#[laravel::test(app = support::app)]
async fn a_team_folder_starts_with_its_own_name(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    let eve = support::member(&app, "eve", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let group = acloud_core::testing::groups::create(&cloud, "staff")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&cloud, group.id, &[mia.user.id])
        .await
        .expect("members");
    let team = cloud.teams.create("Marketing", None).await.expect("team");
    cloud
        .teams
        .set_group(team.id, group.id, Permissions::EDITOR)
        .await
        .expect("role");
    let plans = folder(&cloud, mia.user.id, Some(team.node_id), &["Plans"]).await;
    let plan = file(&cloud, mia.user.id, plans, "q3.txt").await;

    assert_eq!(
        located(&app, &mia, &[plan, team.node_id]).await,
        serde_json::json!([
            at(plan, "team", &["Marketing", "Plans"]),
            at(team.node_id, "team", &[])
        ])
    );
    assert_eq!(located(&app, &eve, &[plan]).await, serde_json::json!([]));
}

#[laravel::test(app = support::app)]
async fn only_signed_in_people_ask_and_not_for_too_much(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let many = |count: u32| {
        let ids: Vec<String> = (1..=count).map(|id| id.to_string()).collect();
        format!("/files/locations?ids={}", ids.join(","))
    };

    app.get("/files/locations?ids=1")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    for refused in [many(201), "/files/locations?ids=one".to_owned()] {
        let response = app
            .get(refused)
            .acting_as(&alice)
            .header("accept", "application/json")
            .await;
        response.assert_status(422);
        assert_eq!(response.json()["field"], "ids");
    }
    app.get(many(200))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok();
}
