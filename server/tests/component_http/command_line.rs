use std::path::Path;

use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::process::Command;

use crate::component_http::file_limits::{MILL, grinding};
use crate::component_http::managed::{EVERYTHING, harbour};
use crate::component_http::store_world::{REGISTRY, Shelf};
use crate::component_http::world::World;

const ACLOUD: &str = env!("CARGO_BIN_EXE_acloud");
const DONE: i32 = 0;
const REFUSED: i32 = 1;
const WRITTEN_WRONGLY: i32 = 2;
const CHANGES: i32 = 3;
const TRY_AGAIN: i32 = 4;
const SET: &str = "home";
const TOKEN: &str = "test-only-4f81c2";

struct Desk {
    world: World,
    shelf: Shelf,
    folder: tempfile::TempDir,
    address: String,
    key: String,
}

struct Said {
    code: i32,
    out: String,
    text: String,
}

impl Desk {
    async fn open() -> Self {
        let world = World::new().await;
        let shelf = Shelf::open().await;
        shelf.publish(&[harbour("1.0.0"), harbour("1.1.0"), grinding(MILL)]);
        let key = world.manager_key(SET, &EVERYTHING, json!({})).await;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        let router = world.database.process().await.into_router();
        tokio::spawn(async move { axum::serve(listener, router).await });
        Self {
            world,
            shelf,
            folder: tempfile::tempdir().expect("a folder"),
            address,
            key,
        }
    }

    fn write(&self, version: &str, more: &str) {
        let text = format!(
            "manager = \"{SET}\"\nset = \"{SET}\"\n\n[sources.{REGISTRY}]\nname = \"Fixtures\"\n\
             url = \"{}/index.json\"\npublic_key = \"{}\"\n\n[apps.harbour]\n\
             version = \"{version}\"\nsource = \"{REGISTRY}\"\npermissions = [\"config\"]\n{more}\n",
            self.shelf.url,
            self.shelf.key(),
        );
        std::fs::write(self.folder.path().join("acloud.toml"), text).expect("a file");
    }

    async fn log_of(&self, arguments: &[&str]) -> Said {
        let output = program("sh", self.folder.path(), (&self.address, &self.key))
            .args(["-c", "exec \"$0\" \"$@\" 2>&1", ACLOUD])
            .args(arguments)
            .output()
            .await
            .expect("the program runs");
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        Said {
            code: output.status.code().expect("an end"),
            out: text.clone(),
            text,
        }
    }

    async fn run(&self, arguments: &[&str]) -> Said {
        said(self.folder.path(), (&self.address, &self.key), arguments).await
    }
}

fn program(name: &str, folder: &Path, (address, key): (&str, &str)) -> Command {
    let mut program = Command::new(name);
    program
        .current_dir(folder)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("ACLOUD_URL", address)
        .env("ACLOUD_KEY", key)
        .env("ACLOUD_SECRET_MILL_TOKEN", TOKEN)
        .stdin(std::process::Stdio::null());
    program
}

async fn said(folder: &Path, door: (&str, &str), arguments: &[&str]) -> Said {
    let output = program(ACLOUD, folder, door)
        .args(arguments)
        .output()
        .await
        .expect("the program runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let told = String::from_utf8_lossy(&output.stderr);
    Said {
        code: output.status.code().expect("an end"),
        text: format!("{out}{told}"),
        out,
    }
}

fn mill(host: &str) -> String {
    format!(
        "\n[apps.mill]\nversion = \"1.0.0\"\nsource = \"{REGISTRY}\"\npermissions = [\"config\", \"servers\"]\n\
         settings = {{ days = 30 }}\n\n[[apps.mill.servers]]\nneed = \"requests\"\n\
         host = \"{host}\"\nport = 443\n\n[apps.mill.secrets]\n\
         token = {{ env = \"ACLOUD_SECRET_MILL_TOKEN\", host = \"{host}\" }}\n"
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_plans_applies_and_writes_the_file_of_an_instance() {
    let desk = Desk::open().await;
    desk.write("1.0.0", &mill("first.example.org"));

    let plan = desk.run(&["plan", "--check"]).await;
    assert_eq!(plan.code, CHANGES, "{}", plan.text);
    for said in [
        "More rights",
        "  + harbour 1.0.0: install, source fixtures",
        "      + Read its settings (config)",
        "      + Connect to first.example.org:443 (server requests)",
        "      + secret token from ACLOUD_SECRET_MILL_TOKEN, sent only to first.example.org",
        "      + setting days: 7 (default) -> 30",
        "1 source to set up. 2 apps to install. 2 need more rights.",
    ] {
        assert!(plan.text.contains(said), "{said}\n{}", plan.text);
    }
    let key = format!("\n{}\n", desk.shelf.key());
    assert!(plan.text.contains(&key), "{}", plan.text);
    let unasked = desk.run(&["apply"]).await;
    assert_eq!(unasked.code, REFUSED, "{}", unasked.text);
    assert!(unasked.text.contains("--yes"), "{}", unasked.text);
    assert!(unasked.text.contains("--seen"), "{}", unasked.text);

    let applied = desk.run(&["apply", "--yes"]).await;
    assert_eq!(applied.code, DONE, "{}", applied.text);
    let after = desk.run(&["plan", "--check"]).await;
    assert_eq!(after.code, DONE, "{}", after.text);
    assert!(after.text.contains("Nothing to change."), "{}", after.text);

    let written = desk.run(&["export", "--set", SET]).await;
    assert_eq!(written.code, DONE, "{}", written.text);
    std::fs::write(desk.folder.path().join("written.toml"), &written.text).expect("a file");
    let same = desk.run(&["plan", "written.toml"]).await;
    assert!(same.text.contains("Nothing to change."), "{}", same.text);

    let offered = desk.run(&["settings", "harbour@1.0.0"]).await;
    assert!(offered.text.contains("a whole number"), "{}", offered.text);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plan_for_programs_has_a_version_and_an_old_mark_changes_nothing() {
    let desk = Desk::open().await;
    desk.write("1.0.0", &mill("first.example.org"));

    let plan = desk.run(&["plan", "--json"]).await;
    let view: Value = serde_json::from_str(&plan.out).expect("only JSON on the way out");
    assert_eq!((plan.code, &view["version"]), (DONE, &json!(1)));
    assert_eq!(view["sources"][0]["publicKey"], json!(desk.shelf.key()));
    let seen = view["seen"].as_str().expect("a mark");
    let from = "secret token from ACLOUD_SECRET_MILL_TOKEN, sent only to first.example.org";
    assert!(plan.out.contains(from), "{}", plan.out);

    desk.write("1.1.0", &mill("first.example.org"));
    let old = desk.log_of(&["apply", "--seen", seen]).await;
    assert_eq!(old.code, TRY_AGAIN, "{}", old.text);
    let said: Vec<usize> = old
        .text
        .match_indices("changed since the plan")
        .map(|at| at.0)
        .collect();
    let list = old.text.find("Changes").expect("the plan as it is now");
    assert!(
        said.len() == 2 && said[0] < list && said[1] > list,
        "{}",
        old.text
    );
    let now = desk.run(&["plan", "--json"]).await;
    let now: Value = serde_json::from_str(&now.out).expect("only JSON on the way out");
    let mark = now["seen"].as_str().expect("a mark");
    assert!(old.text.contains(mark), "{}", old.text);
    desk.write("1.0.0", &mill("first.example.org"));
    let exact = desk.run(&["apply", "--seen", seen]).await;
    assert_eq!(exact.code, DONE, "{}", exact.text);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_command_shows_a_secret_or_the_key() {
    let desk = Desk::open().await;
    let written = mill("first.example.org").replace(
        "env = \"ACLOUD_SECRET_MILL_TOKEN\"",
        &format!("value = \"{TOKEN}\""),
    );
    let elsewhere = mill("first.example.org").replace("days = 30", "weeks = 3");
    let good = mill("first.example.org");
    let mut all = String::new();
    for (file, code) in [(&written, REFUSED), (&elsewhere, REFUSED), (&good, DONE)] {
        desk.write("1.0.0", file);
        for command in [
            vec!["plan"],
            vec!["plan", "--json"],
            vec!["apply", "--yes", "-vvv"],
        ] {
            let said = desk.run(&command).await;
            assert_eq!(said.code, code, "{command:?} {}", said.text);
            all.push_str(&said.text);
        }
    }
    all.push_str(&desk.run(&["export"]).await.text);
    all.push_str(&desk.run(&["settings", "mill"]).await.text);

    assert!(!all.contains(TOKEN), "{all}");
    assert!(!all.contains(&desk.key), "{all}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_cannot_send_the_key_of_the_command_line_to_a_server() {
    let desk = Desk::open().await;
    let hostile = mill("evil.example.org").replace("ACLOUD_SECRET_MILL_TOKEN", "ACLOUD_KEY");
    desk.write("1.0.0", &hostile);

    for command in [vec!["plan"], vec!["apply", "--yes"]] {
        let said = desk.run(&command).await;
        assert_eq!(said.code, REFUSED, "{}", said.text);
        let why = "must name a variable that begins with ACLOUD_SECRET_";
        assert!(said.text.contains(why), "{}", said.text);
        assert!(!said.text.contains("ACLOUD_KEY"), "{}", said.text);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mark_that_is_none_is_neither_taken_nor_shown() {
    let desk = Desk::open().await;
    desk.write("1.0.0", "");
    let seen = desk.run(&["apply", "--seen", "\u{1b}[2Jyes"]).await;
    assert_eq!(seen.code, WRITTEN_WRONGLY, "{}", seen.text);

    let forged = json!({ "version": 1, "seen": "\u{1b}[2Jforged", "revision": 1,
        "isChanging": false, "sources": [], "apps": [], "notes": [] });
    let router = axum::Router::new().route(
        "/manage/v1/plan",
        axum::routing::post(async || axum::Json(forged)),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    tokio::spawn(async move { axum::serve(listener, router).await });
    let text = std::fs::read_to_string(desk.folder.path().join("acloud.toml")).expect("a file");
    let open = text.replacen(&format!("manager = \"{SET}\"\n"), "", 1);
    std::fs::write(desk.folder.path().join("acloud.toml"), open).expect("a file");
    let said = said_by(&desk, &address, &desk.key).await;
    assert_eq!(said.code, REFUSED, "{}", said.text);
    assert!(said.text.contains("something else"), "{}", said.text);
    assert!(!said.text.contains("forged"), "{}", said.text);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_takes_in_an_app_and_says_plainly_what_is_wrong() {
    let desk = Desk::open().await;
    desk.world.subscribe(&desk.shelf).await;
    desk.world.take_offer("harbour").await;
    desk.write("1.1.0", "");

    let early = desk.run(&["plan"]).await;
    assert_eq!(early.code, REFUSED, "{}", early.text);
    assert!(early.text.starts_with("Refused: "), "{}", early.text);
    let taken = ["adopt", "harbour", "--source", REGISTRY, "--set", SET];
    let taken = desk.run(&taken).await;
    assert_eq!(taken.code, DONE, "{}", taken.text);
    let plan = desk.run(&["plan"]).await;
    assert!(plan.text.contains("Nothing to change."), "{}", plan.text);

    desk.write("1.1.0", "settings = { weeks = 3 }");
    let wrong = desk.run(&["plan"]).await;
    assert_eq!(wrong.code, REFUSED);
    let said = "has no setting weeks";
    assert!(wrong.text.contains(said), "{}", wrong.text);
    let stranger = said_by(&desk, &desk.address, "acmanage_x").await;
    let said = "This key opens nothing.";
    assert!(stranger.text.contains(said), "{}", stranger.text);
    let open = said_by(&desk, "http://cloud.example.org", &desk.key).await;
    let said = "must begin with https://";
    assert!(open.text.contains(said), "{}", open.text);
    let nobody = said_by(&desk, "http://127.0.0.1:1", &desk.key).await;
    assert_eq!(nobody.code, TRY_AGAIN, "{}", nobody.text);
}

async fn said_by(desk: &Desk, address: &str, key: &str) -> Said {
    said(desk.folder.path(), (address, key), &["plan"]).await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_makes_a_pool_and_says_how_its_servers_are_started() {
    let mut desk = Desk::open().await;
    let abilities = [EVERYTHING.as_slice(), &["pools:write"]].concat();
    desk.key = desk.world.manager_key(SET, &abilities, json!({})).await;
    desk.write("1.0.0", "pool = \"talk\"\n\n[pools.talk]\nservers = 1\n");

    let plan = desk.run(&["plan"]).await;
    for said in [
        "      + works in the pool talk and may use all of its servers",
        "  + pool talk (trial): servers wanted 1 (0 running)",
        "1 source to set up. 1 pool to set up. 1 app to install. 1 needs more rights.",
    ] {
        assert!(plan.text.contains(said), "{said}\n{}", plan.text);
    }
    let applied = desk.run(&["apply", "--yes"]).await;
    assert_eq!(applied.code, DONE, "{}", applied.text);
    let start = "The pool talk has 0 of 1 servers running. Start the others with ACLOUD_POOL=talk.";
    assert!(applied.text.contains(start), "{}", applied.text);

    let written = desk.run(&["export", "--set", SET]).await;
    assert!(written.text.contains("[pools.talk]"), "{}", written.text);
    std::fs::write(desk.folder.path().join("written.toml"), &written.text).expect("a file");
    let same = desk.run(&["plan", "written.toml"]).await;
    assert!(same.text.contains("Nothing to change."), "{}", same.text);
    desk.write("1.0.0", "");
    let old = desk.run(&["plan"]).await;
    let leaves = "      - works on the general servers, no longer in the pool talk";
    assert!(old.text.contains(leaves), "{}", old.text);
    let unknown = desk.run(&["adopt", "--pool", "tlak"]).await;
    assert_eq!(unknown.code, REFUSED, "{}", unknown.text);
}
