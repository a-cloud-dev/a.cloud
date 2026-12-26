#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, Principal, RuleFields};
use acloud_core::shares::{Grantee, NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::filing::Put;
use acloud_core::testing::history as past;
use acloud_files::Permissions;
use acloud_files::previews::Previews;
use app::support::Account;
use axum::Router;
use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use laravel::prelude::Inject;
use laravel::testing::prelude::*;
use tower::ServiceExt;

const MARK: &str = "geheim";
const FILE: &str = "plan.zip";

struct Scene {
    cloud: Inject<Cloud>,
    router: Router,
    owner: Account,
    reader: Account,
    admin: i64,
    file: i64,
    version: i64,
    token: String,
}

async fn put(cloud: &Cloud, user: i64, parent: i64, name: &str, text: &'static str) -> i64 {
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(text))]);
    let (blob, _) = cloud.blobs.store(stream, None, ()).await.expect("blob");
    let written = cloud.files().put(user, Put::new(parent, name, blob)).await;
    written.expect("file").entry.node.id
}

async fn share(cloud: &Cloud, owner: i64, node: i64, with: NewGrantee) -> Option<String> {
    let terms = ShareTerms {
        permissions: Permissions::READ,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    let made = cloud.shares.create(owner, node, with, terms).await;
    match made.expect("share").grantee {
        Grantee::Link { token, .. } => Some(token),
        _ => None,
    }
}

async fn keep_preview(cloud: &Cloud, person: i64, file: i64) {
    let entry = cloud.files().find(person, file).await.expect("entry");
    let painted = Previews {
        small: MARK.into(),
        large: MARK.into(),
    };
    let etag = &entry.node.etag;
    let kept = past::keep_preview(cloud, file, etag, &painted).await;
    kept.expect("preview");
}

async fn scene(app: &Application) -> Scene {
    let admin = support::member(app, "root", true).await.user.id;
    let owner = support::member(app, "ann", false).await;
    let reader = support::member(app, "bob", false).await;
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;
    let (ann, bob) = (owner.user.id, reader.user.id);
    let root = cloud.files().root(ann).await.expect("root").node.id;
    let docs = cloud.files().create_dir(ann, root, "docs").await;
    let docs = docs.expect("folder").node.id;
    let file = put(&cloud, ann, docs, FILE, "geheim eins").await;
    put(&cloud, ann, docs, FILE, "geheim zwei").await;
    share(&cloud, ann, docs, NewGrantee::User(bob)).await;
    let token = share(&cloud, ann, docs, NewGrantee::Link).await;
    let said = past::comment(&cloud, ann, file, MARK).await;
    said.expect("comment");
    keep_preview(&cloud, ann, file).await;
    let versions = past::versions(&cloud, ann, file).await.expect("versions");

    Scene {
        router: app::http::server::router(app, &cloud),
        version: versions.first().expect("an older version").id,
        token: token.expect("token"),
        cloud,
        owner,
        reader,
        admin,
        file,
    }
}

async fn deny_reading(scene: &Scene, person: i64) {
    let rule = RuleFields {
        name: format!("No reading for {person}"),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(Principal::User(person)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    let made = scene
        .cloud
        .iam
        .create_rule(&scene.cloud.by(scene.admin), &rule)
        .await;
    made.expect("rule");
}

struct Answer {
    path: String,
    status: u16,
    shows: bool,
}

async fn ask(router: &Router, app: &Application, who: Asker<'_>, ways: &[String]) -> Vec<Answer> {
    let mut answers = Vec::new();
    for path in ways {
        let (status, body) = match who {
            Asker::Web(person) => {
                let answer = app.get(path.as_str()).acting_as(person).await;
                (answer.status().as_u16(), answer.text())
            }
            Asker::Link => {
                let answer = app.get(path.as_str()).await;
                (answer.status().as_u16(), answer.text())
            }
            Asker::Client(authorization) => {
                let request = Request::get(path)
                    .header("authorization", authorization)
                    .body(Body::empty())
                    .expect("request");
                let answer = router.clone().oneshot(request).await.expect("answer");
                let status = answer.status().as_u16();
                let body = answer.into_body().collect().await.expect("body").to_bytes();
                (status, String::from_utf8_lossy(&body).into_owned())
            }
        };
        answers.push(Answer {
            path: path.clone(),
            status,
            shows: body.contains(MARK),
        });
    }
    answers
}

#[derive(Clone, Copy)]
enum Asker<'a> {
    Web(&'a Account),
    Client(&'a str),
    Link,
}

fn shown(answers: &[Answer]) -> Vec<&str> {
    let shown = answers.iter().filter(|answer| answer.shows);
    shown.map(|answer| answer.path.as_str()).collect()
}

fn not_answered_with(status: u16, answers: &[Answer]) -> Vec<String> {
    let other = answers.iter().filter(|answer| answer.status != status);
    other
        .map(|answer| format!("{} {}", answer.status, answer.path))
        .collect()
}

fn web_ways(scene: &Scene) -> Vec<String> {
    let (file, version) = (scene.file, scene.version);
    vec![
        format!("/files/{file}/content"),
        format!("/files/{file}/content?download=1"),
        format!("/files/archive?ids={file}"),
        format!("/files/{file}/thumbnail"),
        format!("/versions/{version}/content"),
        format!("/files/{file}/comments"),
    ]
}

fn client_ways(scene: &Scene, name: &str, folder: &str) -> Vec<String> {
    let file = scene.file;
    vec![
        format!("/remote.php/dav/files/{name}/{folder}{FILE}"),
        format!("/remote.php/webdav/{folder}{FILE}"),
        format!("/index.php/core/preview?fileId={file}&x=64&y=64"),
    ]
}

async fn refuses_everything(app: &Application, scene: &Scene, person: &Account, name: &str) {
    let secret = support::app_password(app, person).await;
    let authorization = support::basic(name, &secret);
    let (web, client) = (web_ways(scene), client_ways(scene, name, "docs/"));
    let asked = async || {
        let mut all = ask(&scene.router, app, Asker::Web(person), &web).await;
        all.extend(ask(&scene.router, app, Asker::Client(&authorization), &client).await);
        all
    };
    assert_eq!(shown(&asked().await).len(), web.len() + client.len());

    deny_reading(scene, person.user.id).await;

    let answers = asked().await;
    assert_eq!(shown(&answers), Vec::<&str>::new());
    assert_eq!(not_answered_with(403, &answers), Vec::<String>::new());
}

#[laravel::test(app = support::app)]
async fn a_rule_against_reading_keeps_the_content_from_who_was_given_the_file(app: Application) {
    let scene = scene(&app).await;
    refuses_everything(&app, &scene, &scene.reader, "bob").await;
}

#[laravel::test(app = support::app)]
async fn a_rule_against_reading_keeps_the_content_from_its_owner(app: Application) {
    let scene = scene(&app).await;
    refuses_everything(&app, &scene, &scene.owner, "ann").await;
    app.get("/files").acting_as(&scene.owner).await.assert_ok();
}

#[laravel::test(app = support::app)]
async fn a_link_ends_when_its_sharer_may_no_longer_read(app: Application) {
    let scene = scene(&app).await;
    let (token, file) = (&scene.token, scene.file);
    let ways = [
        format!("/s/{token}/files/{file}/content"),
        format!("/s/{token}/files/{file}/thumbnail"),
    ];
    let asked = async || ask(&scene.router, &app, Asker::Link, &ways).await;
    let page = format!("/s/{token}");
    assert_eq!(shown(&asked().await).len(), ways.len());
    app.get(&page).await.assert_ok();

    deny_reading(&scene, scene.owner.user.id).await;

    let answers = asked().await;
    assert_eq!(shown(&answers), Vec::<&str>::new());
    assert_eq!(not_answered_with(404, &answers), Vec::<String>::new());
    app.get(&page).await.assert_not_found();
}

#[laravel::test(app = support::app)]
async fn who_may_not_read_shares_nothing_over_ocs(app: Application) {
    let scene = scene(&app).await;
    support::member(&app, "second", false).await;
    let secret = support::app_password(&app, &scene.owner).await;
    let authorization = support::basic("ann", &secret);
    deny_reading(&scene, scene.owner.user.id).await;

    let refused = app
        .post("/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json")
        .header("authorization", &authorization)
        .form([
            ("path", "/docs"),
            ("shareType", "0"),
            ("shareWith", "second"),
            ("permissions", "1"),
        ])
        .await;

    assert_eq!(refused.json()["ocs"]["meta"]["statuscode"], 403);
}
