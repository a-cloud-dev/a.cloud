#![expect(dead_code, clippy::expect_used, clippy::panic)]

#[path = "binary_http/client.rs"]
mod client;
#[path = "binary_http/running.rs"]
mod running;
mod support;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Once;

use client::Request;
use running::{PASSWORD, Running, command};
use serde_json::{Value, json};

fn corpus(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/office/tests/corpus");
    std::fs::read(root.join(name)).expect("corpus file")
}

fn office_binary() -> PathBuf {
    static BUILD: Once = Once::new();
    let beside = PathBuf::from(env!("CARGO_BIN_EXE_acloud")).with_file_name("acloud-office");
    BUILD.call_once(|| {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
        let status = std::process::Command::new(cargo)
            .args(["build", "--quiet", "-p", "acloud-office"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .status()
            .expect("build the converter");
        assert!(status.success());
    });
    beside
}

fn page_props(html: &str) -> Value {
    let marker = "<script data-page=\"app\" type=\"application/json\">";
    let start = html.find(marker).expect("an inertia page") + marker.len();
    let end = html[start..]
        .find("</script>")
        .expect("end of the page data")
        + start;
    let json = html[start..end]
        .replace("\\u0022", "\"")
        .replace("\\u003C", "<")
        .replace("\\u003E", ">")
        .replace("\\u0026", "&");
    serde_json::from_str::<Value>(&json).expect("page json")["props"].clone()
}

fn json_of(body: &str) -> Value {
    serde_json::from_str(body).expect("json")
}

async fn start() -> Running {
    Running::start_with(&[(
        "OFFICE_BINARY",
        office_binary().to_string_lossy().into_owned(),
    )])
    .await
}

async fn sign_in(server: &mut Running, login: &str) {
    server.cookies.clear();
    let request = Request::post("/login").json(&json!({"login": login, "password": PASSWORD}));
    assert_eq!(server.send(request).await.0, 302, "sign in as {login}");
}

async fn setup_root() -> Running {
    setup_admin(start().await).await
}

async fn setup_admin(mut server: Running) -> Running {
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    sign_in(&mut server, "root").await;
    server
}

async fn folder_named(server: &mut Running, parent: i64, name: &str) -> i64 {
    let (status, _) = server
        .send(Request::post("/files/folders").json(&json!({"parentId": parent, "name": name})))
        .await;
    assert_eq!(status, 302);
    let (_, html) = server.send(Request::get("/files")).await;
    page_props(&html)["entries"]["data"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|entry| entry["name"] == name)
        .expect("folder")["id"]
        .as_i64()
        .expect("id")
}

async fn share_folder(server: &mut Running, folder: i64, login: &str, role: &str) -> i64 {
    let (status, body) = server
        .send(
            Request::get(&format!("/share-targets?q={login}")).header("accept", "application/json"),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let user = json_of(&body)["people"][0]["id"].as_i64().expect("user");
    let share = json!({"grantee": {"kind": "user", "id": user}, "role": role, "expiresAt": null, "password": null});
    let (status, body) = server
        .send(Request::post(&format!("/files/{folder}/shares")).json(&share))
        .await;
    assert_eq!(status, 201, "{body}");
    json_of(&body)["id"].as_i64().expect("share")
}

async fn lock_minutes(server: &mut Running) {
    let (_, body) = server
        .send(Request::post("/account/apps").json(&json!({"name": "lock"})))
        .await;
    let secret = json_of(&body)["secret"]
        .as_str()
        .expect("secret")
        .to_owned();
    let lock = Request::new("LOCK", "/remote.php/dav/files/root/Team/Minutes.docx")
        .header("authorization", running::basic("root", &secret))
        .header("content-type", "application/xml")
        .header("timeout", "Second-600")
        .body("<?xml version=\"1.0\"?><d:lockinfo xmlns:d=\"DAV:\"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype><d:owner>root</d:owner></d:lockinfo>");
    assert_eq!(server.send(lock).await.0, 200);
}

async fn set_root_quota(server: &mut Running, quota: Option<i64>) {
    let request = Request::new("PUT", "/admin/users/1").json(&json!({
        "displayName": "Root", "email": null, "isAdmin": true,
        "isDisabled": false, "quotaBytes": quota
    }));
    assert_eq!(server.send(request).await.0, 302);
}

async fn root_id(server: &mut Running) -> i64 {
    let (status, html) = server.send(Request::get("/files")).await;
    assert_eq!(status, 200);
    page_props(&html)["folder"]["id"].as_i64().expect("root id")
}

async fn upload(server: &mut Running, parent: i64, name: &str, bytes: Vec<u8>) -> i64 {
    let request = Request::new("PUT", &format!("/files?parentId={parent}&name={name}"))
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .bytes(bytes);
    let (status, body) = server.send(request).await;
    assert_eq!(status, 201, "{body}");
    json_of(&body)["id"].as_i64().expect("id")
}

async fn create_office(server: &mut Running, parent: i64, kind: &str, name: &str) -> i64 {
    let request =
        Request::post("/office").json(&json!({"parentId": parent, "kind": kind, "name": name}));
    let reply = server.send_reply(request).await;
    assert_eq!(reply.status, 302, "{}", reply.body);
    let location = reply.header("location").expect("redirect").to_owned();
    location
        .rsplit('/')
        .next()
        .expect("id")
        .parse()
        .expect("number")
}

async fn editor(server: &mut Running, id: i64) -> Value {
    let (status, html) = server.send(Request::get(&format!("/office/{id}"))).await;
    assert_eq!(status, 200);
    page_props(&html)["editor"].clone()
}

async fn versions(server: &mut Running, id: i64) -> usize {
    let (status, body) = server
        .send(Request::get(&format!("/files/{id}/versions")).header("accept", "application/json"))
        .await;
    assert_eq!(status, 200);
    json_of(&body).as_array().expect("list").len()
}

#[path = "office/bytes.rs"]
mod bytes;
#[path = "office/corpus.rs"]
mod corpus;
#[path = "office/security.rs"]
mod security;

#[tokio::test(flavor = "multi_thread")]
async fn a_document_without_a_folder_is_created_in_the_root() {
    let mut server = setup_root().await;
    let root = root_id(&mut server).await;
    let request =
        Request::post("/office").json(&json!({"kind": "document", "name": "From the shell"}));
    let reply = server.send_reply(request).await;
    assert_eq!(reply.status, 302, "{}", reply.body);
    let id: i64 = reply
        .header("location")
        .expect("redirect")
        .rsplit('/')
        .next()
        .expect("id")
        .parse()
        .expect("number");

    let opened = editor(&mut server, id).await;
    assert_eq!(opened["file"]["name"], "From the shell.docx");
    let (status, body) = server
        .send(Request::get(&format!("/files/folders/{root}")))
        .await;
    assert_eq!(status, 200);
    assert!(body.contains("From the shell.docx"));
}

#[tokio::test(flavor = "multi_thread")]
async fn office_creation_does_not_require_a_converter_for_trusted_blank_files() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let missing = dir.path().join("no-office-converter");
    let running =
        Running::start_with(&[("OFFICE_BINARY", missing.to_string_lossy().into_owned())]).await;
    let mut server = setup_admin(running).await;
    let parent = root_id(&mut server).await;
    for (kind, extension) in [
        ("document", "docx"),
        ("spreadsheet", "xlsx"),
        ("presentation", "pptx"),
    ] {
        let id = create_office(&mut server, parent, kind, "Blank").await;
        let (status, body) = server
            .send(Request::get(&format!("/files/{id}")).header("accept", "application/json"))
            .await;
        assert_eq!(status, 200, "{body}");
        let file = json_of(&body);
        assert_eq!(file["name"], format!("Blank.{extension}"));
        assert!(file["size"].as_u64().expect("file size") > 0);
    }
}
