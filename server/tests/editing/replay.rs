use super::*;
use std::path::PathBuf;

fn docx() -> Vec<u8> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(root.join("../crates/office/tests/corpus/docx/blk-paras-and-tables.docx"))
        .expect("corpus docx")
}

fn editor_binary() -> PathBuf {
    static BUILD: std::sync::Once = std::sync::Once::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/editor/Cargo.toml");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    BUILD.call_once(|| {
        let status = std::process::Command::new(&cargo)
            .args([
                "build",
                "--quiet",
                "--bin",
                "acloud-editor",
                "--manifest-path",
            ])
            .arg(&root)
            .status()
            .expect("cargo build");
        assert!(status.success(), "the editor child builds");
    });
    let out = std::process::Command::new(&cargo)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(&root)
        .output()
        .expect("cargo metadata");
    let meta: Value = serde_json::from_slice(&out.stdout).expect("metadata json");
    let target = meta["target_directory"].as_str().expect("target directory");
    PathBuf::from(target).join("debug").join("acloud-editor")
}

fn office_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_acloud")).with_file_name("acloud-office")
}

pub(super) async fn docx_world() -> World {
    world("notes.docx", docx()).await
}

pub(super) async fn world(name: &str, content: Vec<u8>) -> World {
    let mut server = Running::start_with(&[
        (
            "EDITOR_BINARY",
            editor_binary().to_string_lossy().into_owned(),
        ),
        (
            "OFFICE_BINARY",
            office_binary().to_string_lossy().into_owned(),
        ),
    ])
    .await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    for name in ["bob", "carol", "dave"] {
        make_member(&server, name).await;
    }
    sign_in(&mut server, "root").await;
    let (_, html) = server.send(Request::get("/files")).await;
    let root = page_props(&html)["folder"]["id"].as_i64().expect("root");
    let made = Request::post("/files/folders").json(&json!({"parentId": root, "name": "Team"}));
    assert_eq!(server.send(made).await.0, 302);
    let (_, html) = server.send(Request::get("/files")).await;
    let folder = page_props(&html)["entries"]["data"][0]["id"]
        .as_i64()
        .expect("folder");
    let upload = Request::new("PUT", &format!("/files?parentId={folder}&name={name}"))
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .bytes(content);
    let (status, body) = server.send(upload).await;
    assert_eq!(status, 201, "{body}");
    let file = json_of(&body)["id"].as_i64().expect("file");
    World {
        server,
        file,
        folder,
    }
}

pub(super) fn typed(id: &str, text: &str) -> Value {
    let at = json!({"anchor": {"story": "body", "path": [1], "off": 5}, "focus": {"story": "body", "path": [1], "off": 5}});
    json!({"clientOpId": id, "baseSeq": 0, "command": "text.insert", "params": {"text": text, "@at": at}})
}

pub(super) async fn revision(server: &mut Running, file: i64) -> String {
    let (_, body) = server
        .send(Request::get(&format!("/files/{file}")).header("accept", "application/json"))
        .await;
    json_of(&body)["etag"].as_str().expect("etag").to_owned()
}

pub(super) fn replay_url(file: i64, epoch: i64, up_to: i64, revision: &str) -> String {
    format!("/editing/{file}/checkpoint/replay?epoch={epoch}&upToSeq={up_to}&revision={revision}")
}

pub(super) fn package_text(bytes: &[u8], prefix: &str) -> String {
    let limits = acloud_office::Limits::STANDARD;
    let Ok(mut package) = acloud_office::Package::open(bytes.to_vec(), limits) else {
        return String::new();
    };
    let names: Vec<String> = package
        .names()
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .collect();
    names
        .iter()
        .filter_map(|name| package.read_text(name).ok())
        .collect()
}

pub(super) fn part_names(zip: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut at = 0;
    while let Some(found) = zip
        .get(at..)
        .and_then(|rest| rest.windows(4).position(|w| w == [0x50, 0x4b, 0x01, 0x02]))
    {
        let head = at + found;
        let length = |i: usize| {
            zip.get(head + i..head + i + 2)
                .map_or(0, |b| usize::from(b[0]) | usize::from(b[1]) << 8)
        };
        let (name, extra, comment) = (length(28), length(30), length(32));
        if let Some(bytes) = zip.get(head + 46..head + 46 + name) {
            names.push(String::from_utf8_lossy(bytes).into_owned());
        }
        at = head + 46 + name + extra + comment;
    }
    names.sort();
    names
}

async fn two_typists(server: &mut Running, file: i64) -> i64 {
    let (_, root_hello) = open_at(server, file).await;
    let epoch = root_hello["epoch"].as_i64().expect("epoch");
    let root_conn = root_hello["you"]["connection"]
        .as_str()
        .expect("conn")
        .to_owned();
    assert_eq!(
        post_ops(server, file, &root_conn, epoch, &[typed("r1", "X")])
            .await
            .0,
        200
    );
    sign_in(server, "bob").await;
    let (_, bob_hello) = open_at(server, file).await;
    let bob_conn = bob_hello["you"]["connection"]
        .as_str()
        .expect("conn")
        .to_owned();
    assert_eq!(
        post_ops(server, file, &bob_conn, epoch, &[typed("b1", "Y")])
            .await
            .0,
        200
    );
    epoch
}

#[tokio::test(flavor = "multi_thread")]
async fn two_clients_replay_to_one_checkpoint_that_keeps_the_original_package() {
    let mut w = docx_world().await;
    share(&mut w.server, w.folder, "bob", "editor").await;
    let file = w.file;
    let original = w
        .server
        .send_reply(Request::get(&format!("/files/{file}/content")))
        .await
        .bytes;
    let epoch = two_typists(&mut w.server, file).await;

    let revision = revision(&mut w.server, file).await;
    let (status, stored) = w
        .server
        .send(Request::post(&replay_url(file, epoch, 2, &revision)))
        .await;
    assert_eq!(status, 200, "{stored}");
    assert_eq!(json_of(&stored)["upToSeq"], 2);

    let reply = w
        .server
        .send_reply(Request::get(&format!("/files/{file}/content")))
        .await;
    assert_eq!(&reply.bytes[..2], b"PK");
    assert_ne!(reply.bytes, original);
    let before = part_names(&original);
    let after = part_names(&reply.bytes);
    assert!(
        before.iter().all(|name| after.contains(name)),
        "{before:?} vs {after:?}"
    );
    assert!(
        package_text(&reply.bytes, "word/document.xml").contains("XY"),
        "the second operation lands after the first"
    );
    let (status, _) = w
        .server
        .send(Request::post(&replay_url(file, epoch, 2, &revision)))
        .await;
    assert_eq!(status, 409, "the old revision is stale now");
}

async fn connections_of_one_user(w: &mut World) -> (i64, Value, Value) {
    let file = w.file;
    let (_, first) = open_at(&mut w.server, file).await;
    let (_, second) = open_at(&mut w.server, file).await;
    let epoch = first["epoch"].as_i64().expect("epoch");
    (epoch, first, second)
}

fn connection_of(hello: &Value) -> &str {
    hello["you"]["connection"].as_str().expect("conn")
}

#[tokio::test(flavor = "multi_thread")]
async fn two_connections_of_one_user_are_two_authors_and_the_replay_maps_them_against_each_other() {
    let mut w = docx_world().await;
    let file = w.file;
    let (epoch, first, second) = connections_of_one_user(&mut w).await;
    for (hello, id, text) in [(&first, "a1", "X"), (&second, "b1", "Y")] {
        let conn = connection_of(hello);
        assert_eq!(
            post_ops(&mut w.server, file, conn, epoch, &[typed(id, text)])
                .await
                .0,
            200
        );
    }
    let mut again = Stream::open(
        &w.server,
        &format!("/editing/{file}/stream?since=0&epoch={epoch}"),
    )
    .await;
    again.until("hello").await;
    let one = again.until("op").await;
    let two = again.until("op").await;
    assert_eq!(one["connection"], connection_of(&first));
    assert_eq!(two["connection"], connection_of(&second));
    assert_eq!(one["userId"], two["userId"]);

    let revision = revision(&mut w.server, file).await;
    let (status, stored) = w
        .server
        .send(Request::post(&replay_url(file, epoch, 2, &revision)))
        .await;
    assert_eq!(status, 200, "{stored}");
    let reply = w
        .server
        .send_reply(Request::get(&format!("/files/{file}/content")))
        .await;
    assert!(
        package_text(&reply.bytes, "word/document.xml").contains("XY"),
        "concurrent operations of two tabs keep commit order"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operation_resubmitted_after_a_reconnect_is_stored_under_the_connection_that_landed_it()
{
    let mut w = docx_world().await;
    let file = w.file;
    let (epoch, first, second) = connections_of_one_user(&mut w).await;
    let (old, new) = (connection_of(&first), connection_of(&second));
    for conn in [old, new] {
        let sent = post_ops(&mut w.server, file, conn, epoch, &[typed("p1", "X")]).await;
        assert_eq!((sent.0, sent.1["acks"][0]["seq"].as_i64()), (200, Some(1)));
    }
    let lost = post_ops(&mut w.server, file, new, epoch, &[typed("p2", "Y")]).await;
    assert_eq!(lost.0, 200);

    let mut again = Stream::open(
        &w.server,
        &format!("/editing/{file}/stream?since=0&epoch={epoch}"),
    )
    .await;
    again.until("hello").await;
    let landed = again.until("op").await;
    let resent = again.until("op").await;
    assert_eq!(
        landed["connection"], old,
        "a duplicate keeps the first landing"
    );
    assert_eq!(
        resent["connection"], new,
        "an operation that never landed is stored under the new connection"
    );

    let revision = revision(&mut w.server, file).await;
    let (status, stored) = w
        .server
        .send(Request::post(&replay_url(file, epoch, 2, &revision)))
        .await;
    assert_eq!(status, 200, "{stored}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_cannot_replay_and_a_stranger_gets_nothing() {
    let mut w = docx_world().await;
    share(&mut w.server, w.folder, "carol", "viewer").await;
    let file = w.file;
    let (_, hello) = open_at(&mut w.server, file).await;
    let epoch = hello["epoch"].as_i64().expect("epoch");
    let conn = hello["you"]["connection"]
        .as_str()
        .expect("conn")
        .to_owned();
    assert_eq!(
        post_ops(&mut w.server, file, &conn, epoch, &[typed("r1", "X")])
            .await
            .0,
        200
    );
    let revision = revision(&mut w.server, file).await;
    let url = replay_url(file, epoch, 1, &revision);
    sign_in(&mut w.server, "carol").await;
    assert_eq!(w.server.send(Request::post(&url)).await.0, 403);
    sign_in(&mut w.server, "dave").await;
    assert_eq!(w.server.send(Request::post(&url)).await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exclusive_lock_makes_other_editors_wait_until_it_is_released() {
    let mut w = docx_world().await;
    share(&mut w.server, w.folder, "bob", "editor").await;
    let file = w.file;
    sign_in(&mut w.server, "bob").await;
    let (_bob_stream, bob_hello) = open_at(&mut w.server, file).await;
    let bob_conn = connection_of(&bob_hello).to_owned();
    let bob_cookies = w.server.cookies.clone();
    sign_in(&mut w.server, "root").await;
    let (_root_stream, root_hello) = open_at(&mut w.server, file).await;
    let epoch = root_hello["epoch"].as_i64().expect("epoch");
    let root_conn = connection_of(&root_hello).to_owned();
    let root_cookies = w.server.cookies.clone();
    let (status, held) = w
        .server
        .send(Request::post(&format!(
            "/editing/{file}/lock?connection={root_conn}"
        )))
        .await;
    assert_eq!(status, 200, "{held}");
    assert_eq!(json_of(&held)["held"], true);
    w.server.cookies.clone_from(&bob_cookies);
    let (status, other) = w
        .server
        .send(Request::post(&format!(
            "/editing/{file}/lock?connection={bob_conn}"
        )))
        .await;
    assert_eq!(status, 200);
    assert_eq!(json_of(&other)["held"], false);
    assert_eq!(
        post_ops(&mut w.server, file, &bob_conn, epoch, &[typed("b1", "Y")])
            .await
            .0,
        423
    );
    w.server.cookies = root_cookies;
    assert_eq!(
        post_ops(&mut w.server, file, &root_conn, epoch, &[typed("r1", "X")])
            .await
            .0,
        200
    );
    let (status, _) = w
        .server
        .send(Request::new(
            "DELETE",
            &format!("/editing/{file}/lock?connection={root_conn}"),
        ))
        .await;
    assert_eq!(status, 204);
    w.server.cookies = bob_cookies;
    assert_eq!(
        post_ops(&mut w.server, file, &bob_conn, epoch, &[typed("b1", "Y")])
            .await
            .0,
        200
    );
}
