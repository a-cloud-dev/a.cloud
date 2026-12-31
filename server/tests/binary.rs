#![expect(clippy::expect_used, clippy::panic)]

use crate::client;
use crate::running;
use client::Request;
use running::{HOST, PASSWORD, Running, basic, command};

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread")]
async fn the_compiled_binary_serves_the_whole_product_from_an_empty_database() {
    let mut server = Running::start().await;

    let (status, body) = server.send(Request::get("/status.php")).await;
    assert_eq!(status, 200);
    let status_json: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(status_json["installed"], true);
    assert_eq!(status_json["maintenance"], false);

    let (status, page) = server.send(Request::get("/setup")).await;
    assert_eq!(status, 200);
    assert!(
        page.contains("auth") && page.contains("Setup"),
        "unexpected page: {}",
        &page[..page.len().min(800)]
    );

    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    assert_eq!(server.send(Request::get("/files")).await.0, 200);

    let (status, body) = server
        .send(Request::post("/account/apps").json(&json!({"name": "binary test"})))
        .await;
    assert_eq!(status, 201);
    let secret = serde_json::from_str::<Value>(&body).expect("json")["secret"]
        .as_str()
        .expect("secret")
        .to_owned();

    let propfind = Request::new("PROPFIND", "/remote.php/dav/files/root/")
        .header("authorization", basic("root", &secret))
        .header("depth", "0");
    assert_eq!(server.send(propfind).await.0, 207);

    login_flow_ends_in_a_webdav_put(&mut server).await;
    created_users_can_log_in(&mut server).await;
    healthcheck_succeeds(&server);
    the_sweep_runs_inside_the_server(&server);
    terminates_cleanly(&mut server);
    no_change_of_rights_waits_for_it(&server).await;
}

async fn login_flow_ends_in_a_webdav_put(server: &mut Running) {
    let (status, body) = server
        .send(Request::post("/index.php/login/v2").header("user-agent", "Nextcloud-android"))
        .await;
    assert_eq!(status, 200);
    let flow: Value = serde_json::from_str(&body).expect("json");
    let poll = flow["poll"]["token"].as_str().expect("poll").to_owned();
    let login = flow["login"].as_str().expect("login").to_owned();
    assert!(login.starts_with(&format!("https://{HOST}/login/flow/")));
    let flow_token = login.rsplit('/').next().expect("token").to_owned();
    let poll_path = format!("/index.php/login/v2/poll?token={poll}");

    assert_eq!(server.send(Request::post(&poll_path)).await.0, 404);
    assert_eq!(
        server
            .send(Request::post(&format!("/login/flow/{flow_token}")))
            .await
            .0,
        302
    );

    let (status, body) = server.send(Request::post(&poll_path)).await;
    assert_eq!(status, 200);
    let credentials: Value = serde_json::from_str(&body).expect("json");
    let authorization = basic(
        credentials["loginName"].as_str().expect("login"),
        credentials["appPassword"].as_str().expect("password"),
    );

    let put = Request::new("PUT", "/remote.php/dav/files/root/hello.txt")
        .header("authorization", authorization.clone())
        .body("hello from a client");
    assert_eq!(server.send(put).await.0, 201);
    let get =
        Request::get("/remote.php/dav/files/root/hello.txt").header("authorization", authorization);
    assert_eq!(
        server.send(get).await,
        (200, "hello from a client".to_owned())
    );
}

async fn created_users_can_log_in(server: &mut Running) {
    let mut creating = command(&server.environment)
        .args([
            "user:create",
            "bob",
            "--display-name",
            "Bob",
            "--password-stdin",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .expect("start user:create");
    let mut typed = creating.stdin.take().expect("its input");
    writeln!(typed, "{PASSWORD}").expect("type the password");
    drop(typed);
    let created = creating.wait().expect("run user:create");
    assert!(created.success(), "user:create exited with {created}");

    let rows = Request::get("/admin/audit/export?action=admin.user.create");
    let (status, rows) = server.send(rows).await;
    assert_eq!(status, 200);
    let row = rows.lines().find(|row| row.contains("bob"));
    let row = row.expect("a row for the new user");
    assert!(row.contains("console"), "{row}");
    assert!(!row.contains(PASSWORD));

    server.cookies.clear();
    let wrong =
        Request::post("/login").json(&json!({"login": "bob", "password": "wrong password"}));
    assert_eq!(server.send(wrong).await.0, 422);
    let right = Request::post("/login").json(&json!({"login": "bob", "password": PASSWORD}));
    assert_eq!(server.send(right).await.0, 302);
    assert_eq!(server.send(Request::get("/files")).await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_roles_of_the_command_choose_the_background_jobs() {
    let roles = |named: &str| [("ACLOUD_ROLES", named.to_owned())];
    let (mcp, files) = (roles("mcp"), roles("files"));
    let sweeping = Running::start_as(&["serve", "--roles=files"], &mcp);
    let other = Running::start_as(&["serve", "--roles=mcp"], &files);
    let (sweeping, other) = tokio::join!(sweeping, other);

    the_sweep_runs_inside_the_server(&sweeping);
    tokio::time::sleep(Duration::from_secs(3)).await;

    let log = std::fs::read_to_string(&other.log).expect("log");
    assert!(!log.contains("storage swept"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_says_that_its_pool_does_not_exist_and_serves_on() {
    let pool = [("ACLOUD_POOL", " tlak ".to_owned())];
    let server = Running::start_as(&["serve"], &pool).await;

    let page = server.exchange(Request::get("/status.php")).await;
    assert_eq!(page.expect("a page").status, 200);
    let log = std::fs::read_to_string(&server.log).expect("log");
    assert!(log.contains("names a pool that does not exist"), "{log}");
    let mut environment = server.environment.clone();
    environment.retain(|(name, _)| *name != "ACLOUD_POOL");
    environment.push(("ACLOUD_POOL", "Talk".to_owned()));
    let refused = command(&environment)
        .arg("serve")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("serve");
    let said = [refused.stdout, refused.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(!refused.status.success());
    assert!(said.contains("ACLOUD_POOL must be"), "{said}");
}

fn the_sweep_runs_inside_the_server(server: &Running) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if std::fs::read_to_string(&server.log).is_ok_and(|log| log.contains("storage swept")) {
            return;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    panic!("the hourly sweep never ran in the serving process");
}

fn healthcheck_succeeds(server: &Running) {
    let status = command(&server.environment)
        .arg("healthcheck")
        .status()
        .expect("run healthcheck");

    assert!(status.success(), "healthcheck exited with {status}");
}

fn terminates_cleanly(server: &mut Running) {
    let sent = Command::new("kill")
        .args(["-TERM", &server.child.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = server.child.try_wait().expect("poll") {
            assert!(status.success(), "the server exited with {status}");
            return;
        }
        assert!(Instant::now() < deadline, "the server ignored SIGTERM");
        std::thread::sleep(Duration::from_millis(100));
    }
}

async fn no_change_of_rights_waits_for_it(stopped: &Running) {
    let database = stopped
        .environment
        .iter()
        .find_map(|(name, url)| (*name == "DATABASE_URL").then_some(url))
        .expect("the database of the server");
    let waited_for = acloud_core::testing::rights::nodes_waited_for(database)
        .await
        .expect("nodes");
    assert_eq!(waited_for, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_says_that_it_leaves_and_serves_on_until_the_others_took_over() {
    let staying = Running::start().await;
    let mut leaving = staying.beside().await;
    let up = async || {
        let asked = leaving.exchange(Request::get("/up")).await;
        asked.map(|reply| reply.status).unwrap_or_default()
    };
    assert_eq!(up().await, 200);

    let sent = Command::new("kill")
        .args(["-TERM", &leaving.child.id().to_string()])
        .status();
    assert!(sent.expect("kill").success());
    let said = async {
        while up().await != 503 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let said = tokio::time::timeout(Duration::from_secs(20), said).await;

    assert!(said.is_ok(), "it never said that it leaves");
    let page = leaving.exchange(Request::get("/status.php")).await;
    assert_eq!(page.expect("served to the end").status, 200);
    assert_eq!(
        staying
            .exchange(Request::get("/up"))
            .await
            .expect("up")
            .status,
        200
    );
    let stopped = Instant::now() + Duration::from_secs(20);
    while leaving.child.try_wait().expect("poll").is_none() {
        assert!(Instant::now() < stopped, "it never stopped");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_list_shows_every_application_command() {
    let environment = vec![
        ("PATH", std::env::var("PATH").unwrap_or_default()),
        (
            "DATABASE_URL",
            "postgres://nobody@127.0.0.1:1/none".to_owned(),
        ),
        (
            "DATA_DIR",
            std::env::temp_dir()
                .join("acloud-list")
                .to_string_lossy()
                .into_owned(),
        ),
        ("APP_URL", format!("https://{HOST}")),
    ];
    let output = command(&environment)
        .arg("list")
        .stdout(Stdio::piped())
        .output()
        .expect("list");
    let text = String::from_utf8_lossy(&output.stdout);

    for name in ["serve", "healthcheck", "user:create"] {
        assert!(
            text.contains(name),
            "`{name}` is missing from the list:\n{text}"
        );
    }
}
