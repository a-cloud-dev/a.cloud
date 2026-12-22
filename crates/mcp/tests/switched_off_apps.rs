#![expect(clippy::expect_used)]

use acloud_core::agents::{NewAgentToken, READ};
use acloud_core::projects::NewProject;
use acloud_core::projects::model::NewIssue;
use acloud_core::users::NewUser;
use acloud_core::wiki::{SpaceFields, SpaceStarter};
use acloud_core::{Cloud, CloudConfig};
use serde_json::{Value, json};

struct Agent {
    client: reqwest::Client,
    url: String,
    secret: String,
}

impl Agent {
    async fn ask(&self, method: &str, params: Value) -> Value {
        self.client
            .post(&self.url)
            .bearer_auth(&self.secret)
            .header("accept", "application/json, text/event-stream")
            .header("content-type", "application/json")
            .body(
                json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string(),
            )
            .send()
            .await
            .expect("request")
            .json()
            .await
            .expect("json")
    }

    async fn call(&self, name: &str, arguments: Value) -> Value {
        let params = json!({"name": name, "arguments": arguments});
        self.ask("tools/call", params).await["result"].clone()
    }

    async fn tool_names(&self) -> Vec<String> {
        self.ask("tools/list", json!({})).await["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
            .collect()
    }

    async fn found_kinds(&self) -> Vec<String> {
        let result = self
            .call("search_suite", json!({"query": "zeppelin"}))
            .await;
        let mut kinds: Vec<String> = result["structuredContent"]["items"]
            .as_array()
            .expect("items")
            .iter()
            .filter_map(|item| item["kind"].as_str().map(str::to_owned))
            .collect();
        kinds.sort();
        kinds.dedup();
        kinds
    }
}

async fn seed_wiki(cloud: &Cloud, user: i64) {
    let space = SpaceFields {
        key: "ZEP".to_owned(),
        name: "Zeppelin".to_owned(),
        color: "#1a73e8".to_owned(),
        ..SpaceFields::default()
    };
    let space = cloud
        .wiki
        .create_space(user, &space, SpaceStarter::Blank, "en")
        .await
        .expect("space");
    let page = cloud
        .wiki
        .create_page(user, space.id, None, "Zeppelin manual", None, "en")
        .await
        .expect("page");
    cloud
        .wiki
        .publish(user, page, None, None, None, "")
        .await
        .expect("publish");
}

async fn seed_issue(cloud: &Cloud, user: i64) {
    let project = NewProject {
        key: "ZEP".to_owned(),
        name: "Airship".to_owned(),
        kind: "kanban".to_owned(),
        color: None,
        lead_id: None,
        description: None,
    };
    let project = cloud
        .projects
        .create(user, &project)
        .await
        .expect("project");
    let config = cloud
        .projects
        .config(user, project.id)
        .await
        .expect("config");
    let issue = NewIssue {
        type_id: config.types.first().expect("type").id,
        summary: "Zeppelin hangar".to_owned(),
        assignee_id: Some(user),
        ..NewIssue::default()
    };
    cloud
        .projects
        .create_issue(user, project.id, &issue)
        .await
        .expect("issue");
}

async fn seed(cloud: &Cloud) -> i64 {
    let user = cloud
        .users
        .create(NewUser {
            username: "anna".to_owned(),
            display_name: "Anna".to_owned(),
            email: None,
            password: "correct horse battery".to_owned(),
            is_admin: true,
            quota_bytes: None,
        })
        .await
        .expect("user")
        .id;
    seed_wiki(cloud, user).await;
    seed_issue(cloud, user).await;
    cloud.search.index_now().await.expect("index");
    user
}

async fn agent(cloud: &Cloud, user: i64) -> Agent {
    let root = cloud.files.root(user).await.expect("root").node.id;
    let token = NewAgentToken {
        name: "Claude".to_owned(),
        scopes: READ,
        folder_ids: vec![root],
        days: 1,
    };
    let (_, secret) = cloud.agents.issue(user, token).await.expect("token");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    let router = acloud_mcp::router(cloud.clone(), &format!("http://{address}"));
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    Agent {
        client: reqwest::Client::new(),
        url: format!("http://{address}{}", acloud_mcp::PATH),
        secret,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn agents_cannot_reach_switched_off_apps() {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let database = acloud_core::testing::create_database(&base)
        .await
        .expect("database");
    let data = tempfile::tempdir().expect("data");
    let cloud = Cloud::open(&CloudConfig {
        database_url: database.url.clone(),
        data: data.path().to_owned(),
        max_connections: 8,
    })
    .await
    .expect("cloud");
    let user = seed(&cloud).await;
    let agent = agent(&cloud, user).await;

    assert!(
        agent
            .tool_names()
            .await
            .contains(&"list_my_issues".to_owned())
    );
    assert_eq!(agent.found_kinds().await, ["issue", "wiki"]);

    cloud
        .settings
        .set("instance.apps_off", "wiki,projects")
        .await
        .expect("setting");

    let names = agent.tool_names().await;
    assert!(names.contains(&"search_suite".to_owned()));
    for tool in ["list_wiki_spaces", "read_wiki_page", "list_my_issues"] {
        assert!(!names.contains(&tool.to_owned()), "{tool} is still listed");
        let result = agent.call(tool, json!({"page_id": 1})).await;
        assert_eq!(result["isError"], json!(true), "{tool}: {result}");
    }
    assert_eq!(agent.found_kinds().await, Vec::<String>::new());
}
