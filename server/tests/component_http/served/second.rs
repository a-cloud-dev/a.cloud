use std::fs;

use acloud_plugins::sha256_hex;

use super::*;

const APP: &str = "notes-sync";
const NOTES: &str = "/remote.php/dav/notes";
const PACKAGE: &str = "ACLOUD_SERVE_PACKAGE";

async fn installed() -> Doors {
    let file = std::env::var(PACKAGE).expect("the package server/tests/fixtures/notes-sync builds");
    let package = fs::read(file).expect("a readable package");
    let world = World::new().await;
    let (status, body) = world.submit(APP, "0.1.0", &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{APP}/component-desired");
    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    let digest = sha256_hex(&package);
    let asked = [
        ("acloud:platform/identity", None),
        ("acloud:platform/sql", None),
        ("serve", Some(NOTES)),
        ("serve", Some("/notes-sync")),
    ];
    for (capability, resource) in asked {
        let body = json!({
            "plugin": APP, "digest": digest,
            "capability": capability, "resource": resource, "granted": true,
        });
        let (status, body) = world
            .admin_send("PUT", "/admin/plugins/components/grants", body)
            .await;
        assert_eq!(status, 302, "{body}");
    }
    let body = json!({
        "artifacts": [{ "plugin": APP, "digest": digest }],
        "expectedRevision": world.revision().await,
    });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await;
    assert_eq!(status, 302, "{body}");
    signed_in(world).await
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs ACLOUD_SERVE_PACKAGE from server/tests/fixtures/notes-sync/build.sh"]
async fn a_second_app_built_with_the_sdk_keeps_notes_for_other_programs() {
    let doors = installed().await;
    let folder = format!("{NOTES}/{}", doors.world.member.user.username);
    let note = format!("{folder}/first.txt");
    let auth = [("authorization", doors.basic.as_str())];

    let kept = doors.send("PUT", &note, &auth, b"a note".to_vec()).await;
    assert_eq!(kept.status, 201, "{}", kept.body);
    let listed = doors.ask("PROPFIND", &folder, &[("depth", "1")]).await;
    assert_eq!(listed.status, 207, "{}", listed.body);
    assert!(listed.body.contains("first.txt"), "{}", listed.body);
    assert_eq!(doors.ask("GET", &note, &[]).await.body, "a note");

    let target = format!("http://cloud.test{folder}/second.txt");
    let moved = doors.ask("MOVE", &note, &[("destination", &target)]).await;
    assert_eq!(moved.status, 201, "{}", moved.body);
    let elsewhere = [("destination", "http://cloud.test/remote.php/dav/files/x")];
    let kept_home = doors
        .ask("MOVE", &format!("{folder}/second.txt"), &elsewhere)
        .await;
    assert_eq!(kept_home.status, 403, "{}", kept_home.body);
    let gone = doors
        .ask("DELETE", &format!("{folder}/second.txt"), &[])
        .await;
    assert_eq!(gone.status, 204, "{}", gone.body);

    let hostile = doors.ask("GET", "/notes-sync/hostile", &[]).await;
    assert_eq!(hostile.header("content-type"), "application/octet-stream");
    assert_eq!(hostile.header("set-cookie"), "");
    assert_eq!(hostile.header("location"), "");

    let principal = format!(
        "/remote.php/dav/principals/users/{}/",
        doors.world.member.user.username
    );
    let ask = br#"<d:propfind xmlns:d="DAV:" xmlns:n="urn:example:notes"><d:prop><n:notes-home-set/></d:prop></d:propfind>"#;
    let headers = [("authorization", doors.basic.as_str()), ("depth", "0")];
    let found = doors
        .send("PROPFIND", &principal, &headers, ask.to_vec())
        .await;
    assert!(found.body.contains(&format!("{folder}/")), "{}", found.body);
}
