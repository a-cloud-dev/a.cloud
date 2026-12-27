#![expect(clippy::unwrap_used, clippy::panic)]

use acloud_core::Cloud;
use acloud_core::agents::{AgentSession, NewAgentToken, READ, WRITE};
use acloud_core::testing::filing::Put;
use acloud_core::users::NewUser;
use acloud_tools::{Caller, Tool, Who, all, run};
use bytes::Bytes;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

const HIDDEN: &str = "lake";

struct Place {
    folder: i64,
    file: i64,
}

struct Fixture {
    cloud: Cloud,
    user: i64,
    owner: i64,
    session: AgentSession,
    inside: Place,
    outside: Place,
    _data: tempfile::TempDir,
}

async fn place(cloud: &Cloud, user: i64, (folder, file): (&str, &str), text: &str) -> Place {
    let files = cloud.files();
    let root = files.root(user).await.unwrap().node.id;
    let folder = files.create_dir(user, root, folder).await.unwrap().node.id;
    let bytes = Bytes::from(text.to_owned());
    let content = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes)]);
    let blob = cloud.blobs.store(content, None, ()).await.unwrap().0;
    let picture = Put::new(folder, format!("{file}.png"), blob.clone());
    files.put(user, picture).await.unwrap();
    let written = files.put(user, Put::new(folder, format!("{file}.txt"), blob));
    let file = written.await.unwrap().entry.node.id;
    Place { folder, file }
}

async fn person(cloud: &Cloud, name: &str) -> i64 {
    let new = NewUser {
        username: name.to_owned(),
        display_name: name.to_owned(),
        email: None,
        password: "correct horse battery".to_owned(),
        is_admin: false,
        quota_bytes: None,
    };
    let by = acloud_core::iam::By::System("test");
    cloud.users.create(&by, new).await.unwrap().id
}

async fn fixture(pool: PgPool, is_outside_with_another: bool) -> Fixture {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::with_pool(pool, data.path()).unwrap();
    let user = person(&cloud, "ann").await;
    let owner = match is_outside_with_another {
        true => person(&cloud, "bob").await,
        false => user,
    };
    let inside = place(&cloud, user, ("granted", "meadow"), "grass").await;
    let outside = place(
        &cloud,
        owner,
        ("kept lake", "the lake"),
        "a lake in the woods",
    )
    .await;
    let key = NewAgentToken {
        apps: Vec::new(),
        name: "agent".to_owned(),
        scopes: READ | WRITE,
        folder_ids: vec![inside.folder],
        days: 30,
    };
    let secret = cloud.agents.issue(user, key).await.unwrap().1;
    let session = cloud.agents.authenticate(&secret).await.unwrap();
    while cloud.search.index_now().await.unwrap().done > 0 {}
    Fixture {
        cloud,
        user,
        owner,
        session,
        inside,
        outside,
        _data: data,
    }
}

fn choices(name: &str, about: &Value, fixture: &Fixture) -> Vec<Value> {
    let (inside, outside) = (&fixture.inside, &fixture.outside);
    match (name, about["type"].as_str()) {
        ("folder_id" | "parent_id" | "new_parent_id" | "file_id", _) => vec![
            json!(outside.folder),
            json!(outside.file),
            json!(inside.folder),
            json!(inside.file),
        ],
        ("limit" | "max_bytes", _) => vec![about["maximum"].clone()],
        ("kind", _) => vec![Value::Null, json!("file")],
        ("overwrite", _) => vec![json!(true)],
        ("name" | "new_name" | "content", _) => vec![json!("brook.txt")],
        (_, Some("string")) => vec![json!(HIDDEN)],
        _ => panic!("say what {name} may point at, so that this test tries it"),
    }
}

fn asked(tool: &Tool, fixture: &Fixture) -> Vec<Map<String, Value>> {
    let properties = tool.input["properties"].as_object().unwrap();
    properties
        .iter()
        .fold(vec![Map::new()], |inputs, (name, about)| {
            let choices = choices(name, about, fixture);
            let with = |input: &Map<String, Value>, choice: &Value| {
                let mut input = input.clone();
                input.insert(name.clone(), choice.clone());
                input
            };
            inputs
                .iter()
                .flat_map(|input| choices.iter().map(move |choice| with(input, choice)))
                .collect()
        })
}

async fn kept(fixture: &Fixture) -> Vec<(i64, String, i64)> {
    let files = fixture.cloud.files();
    let below = files.children(fixture.owner, fixture.outside.folder).await;
    let root = files.root(fixture.owner).await.unwrap().node.id;
    let beside = files.children(fixture.owner, root).await.unwrap();
    let all = below.unwrap().into_iter().chain(beside);
    all.filter(|entry| entry.node.id != fixture.inside.folder)
        .map(|entry| (entry.node.id, entry.name, entry.node.size))
        .collect()
}

async fn nothing_outside_is_reached(fixture: &Fixture, who: Who<'_>) {
    let before = kept(fixture).await;
    let caller = Caller {
        cloud: &fixture.cloud,
        who,
        trust: None,
    };
    for tool in all() {
        for input in asked(tool, fixture) {
            let answer = match run(&caller, tool.name, &input).await {
                Ok(done) => format!("{} {} {}", done.text, done.data, done.audit),
                Err(refused) => refused.message().to_owned(),
            };
            let is_told = answer.contains(HIDDEN) || answer.contains("woods");
            assert!(!is_told, "{} {input:?}: {answer}", tool.name);
        }
        assert_eq!(kept(fixture).await, before, "{}", tool.name);
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn no_tool_lets_a_key_reach_what_lies_outside_its_folders(pool: PgPool) {
    let fixture = fixture(pool, false).await;
    nothing_outside_is_reached(&fixture, Who::Key(&fixture.session)).await;
}

#[sqlx::test(migrations = "../core/migrations")]
async fn no_tool_lets_a_person_reach_what_belongs_to_another(pool: PgPool) {
    let fixture = fixture(pool, true).await;
    nothing_outside_is_reached(&fixture, Who::Person(fixture.user)).await;
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_key_and_its_person_reach_what_is_theirs(pool: PgPool) {
    let fixture = fixture(pool, false).await;
    for who in [Who::Key(&fixture.session), Who::Person(fixture.user)] {
        let caller = Caller {
            cloud: &fixture.cloud,
            who,
            trust: None,
        };
        for (name, input) in [
            ("search_files", json!({"query": "meadow"})),
            ("find_photos", json!({"query": "meadow"})),
            ("search_suite", json!({"query": "meadow"})),
            ("list_folder", json!({"folder_id": fixture.inside.folder})),
            ("list_activity", json!({})),
        ] {
            let done = run(&caller, name, input.as_object().unwrap())
                .await
                .unwrap();
            assert!(done.data.to_string().contains("meadow"), "{name}");
        }
    }
}
