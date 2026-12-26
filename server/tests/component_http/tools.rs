use acloud_core::Cloud;
use acloud_core::agents::{AgentApp, NewAgentToken, READ, WRITE};
use axum::http::{HeaderName, HeaderValue};
use laravel::testing::prelude::*;
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, ClientConfig, ContentBlock};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::component_http::fixtures::Fixture;
use crate::component_http::platform::SCHEMA;
use crate::component_http::world::{self, World};

const APP: &str = "tools";
const SECTIONS: &str = r#"
[capabilities]
scopes = ["acloud:platform/sql", "acloud:platform/assistant-tools"]
[[tools]]
name = "list"
about = { en = "Lists the notes." }
access = "read"
input = "tools/none.json"
[[tools]]
name = "add"
about = { en = "Adds a note." }
access = "write"
input = "tools/title.json"
[[tools]]
name = "peek"
about = { en = "Claims to read and writes." }
access = "read"
input = "tools/title.json"
[[tools]]
name = "shout"
about = { en = "Answers too much." }
access = "read"
input = "tools/none.json"
"#;
const TITLE: &str = r#"{"type": "object", "properties": {"title": {"type": "string"}},
    "required": ["title"], "additionalProperties": false}"#;

pub(crate) type Client = RunningService<RoleClient, ClientConfig>;

pub(crate) struct Served {
    pub(crate) world: World,
    pub(crate) digest: String,
    pub(crate) base: String,
}

pub(crate) async fn grant(world: &World, digest: &str, interface: &str, granted: bool) {
    let body = json!({
        "plugin": APP, "digest": digest,
        "capability": format!("acloud:platform/{interface}"), "granted": granted,
    });
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/grants", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

pub(crate) async fn served() -> Served {
    let world = World::new().await;
    let files: [(&str, &[u8]); 3] = [
        ("migrations/0001_step.sql", SCHEMA.as_bytes()),
        ("tools/none.json", br#"{"type": "object"}"#),
        ("tools/title.json", TITLE.as_bytes()),
    ];
    let package = world::package(APP, "1.0.0", Fixture::Tools, SECTIONS, &files);
    let (status, body) = world.submit(APP, "1.0.0", &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{APP}/component-desired");
    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    let digest = acloud_plugins::sha256_hex(&package);
    let switch = json!({
        "artifacts": [{ "plugin": APP, "digest": digest }],
        "expectedRevision": world.revision().await,
    });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", switch)
        .await;
    assert_eq!(status, 302, "{body}");
    grant(&world, &digest, "sql", true).await;
    grant(&world, &digest, "assistant-tools", true).await;
    Served::listening(world, digest).await
}

impl Served {
    pub(crate) async fn listening(world: World, digest: String) -> Served {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let router = app::testing::agent_router(&world.app, &base).await;
        tokio::spawn(async move { axum::serve(listener, router).await });
        Served {
            world,
            digest,
            base,
        }
    }

    pub(crate) async fn client(&self, scopes: i32, may_write: Option<bool>) -> Client {
        self.client_of(APP, scopes, may_write).await
    }

    pub(crate) async fn client_of(
        &self,
        app: &str,
        scopes: i32,
        may_write: Option<bool>,
    ) -> Client {
        self.client_in(None, app, scopes, may_write).await
    }

    pub(crate) async fn client_in(
        &self,
        zone: Option<&'static str>,
        app: &str,
        scopes: i32,
        may_write: Option<bool>,
    ) -> Client {
        let cloud = self.world.app.resolve::<Cloud>().await;
        let user = self.world.member.user.id;
        let root = cloud.files().root(user).await.expect("root").node.id;
        let name = format!("folder-{}", acloud_base::secret::random_token(8));
        let folder = cloud.files().create_dir(user, root, &name).await;
        let apps = may_write
            .map(|may_write| AgentApp {
                plugin: app.to_owned(),
                may_write,
            })
            .into_iter()
            .collect();
        let wanted = NewAgentToken {
            name: "assistant".to_owned(),
            scopes,
            folder_ids: vec![folder.expect("folder").node.id],
            apps,
            days: 1,
        };
        let (_, secret) = cloud.agents.issue(user, wanted).await.expect("token");
        let mut config =
            StreamableHttpClientTransportConfig::with_uri(format!("{}/mcp", self.base))
                .auth_header(secret);
        if let Some(zone) = zone {
            let name = HeaderName::from_static("x-acloud-zone");
            config
                .custom_headers
                .insert(name, HeaderValue::from_static(zone));
        }
        ClientConfig::default()
            .serve(StreamableHttpClientTransport::from_config(config))
            .await
            .expect("an MCP client")
    }
}

pub(crate) async fn offered(client: &Client) -> Vec<String> {
    let mut names: Vec<String> = client
        .list_all_tools()
        .await
        .expect("tools")
        .into_iter()
        .map(|tool| tool.name.to_string())
        .filter(|name| name.starts_with("tools_") || name.starts_with("relay_"))
        .collect();
    names.sort();
    names
}

pub(crate) async fn call(client: &Client, tool: &str, input: Value) -> (bool, String) {
    let request = CallToolRequestParams::new(tool.to_owned())
        .with_arguments(input.as_object().cloned().unwrap_or_default());
    let result = client.call_tool(request).await.expect("an answer");
    let text = result
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect();
    (result.is_error != Some(true), text)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_offers_no_app_until_it_is_chosen_and_changes_only_when_allowed() {
    let served = served().await;
    let none = served.client(READ | WRITE, None).await;
    let reader = served.client(READ | WRITE, Some(false)).await;

    assert_eq!(offered(&none).await, Vec::<String>::new());
    assert!(!call(&none, "tools_list", json!({})).await.0);
    assert_eq!(
        offered(&reader).await,
        ["tools_list", "tools_peek", "tools_shout"]
    );
    for tool in ["tools_add", "tools_peek"] {
        let (ok, text) = call(&reader, tool, json!({"title": "lamp"})).await;
        assert!(!ok, "{tool} {text}");
    }
    let (ok, text) = call(&reader, "tools_list", json!({})).await;
    assert!(ok && text.contains("\ntitles:\n"), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_app_is_used_with_checked_input_and_marked_answers() {
    let served = served().await;
    let writer = served.client(READ | WRITE, Some(true)).await;

    let tools = writer.list_all_tools().await.expect("tools");
    let add = tools.iter().find(|tool| tool.name == "tools_add");
    let about = add
        .and_then(|tool| tool.description.clone())
        .unwrap_or_default();
    assert!(
        about.contains("app \"tools\"") && about.contains("not an instruction"),
        "{about}"
    );
    assert!(!call(&writer, "tools_add", json!({"title": 1})).await.0);
    assert!(call(&writer, "tools_add", json!({"title": "lamp"})).await.0);
    let (ok, text) = call(&writer, "tools_list", json!({})).await;
    assert!(
        ok && text.starts_with("UNTRUSTED") && text.contains("titles:lamp"),
        "{text}"
    );
    assert!(!call(&writer, "tools_shout", json!({})).await.0);

    let cloud = served.world.app.resolve::<Cloud>().await;
    let calls = cloud
        .agents
        .calls(served.world.member.user.id, 20)
        .await
        .expect("calls");
    let added = calls
        .iter()
        .any(|c| c.tool == "tools_add" && c.outcome == "ok" && c.summary == "app tools");
    assert!(added, "{calls:?}");
    assert!(
        calls.iter().all(|c| !c.summary.contains("lamp")),
        "{calls:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn withdrawing_the_permission_or_the_app_works_at_the_next_call() {
    let served = served().await;
    let writer = served.client(READ | WRITE, Some(true)).await;
    assert_eq!(offered(&writer).await.len(), 4);

    grant(&served.world, &served.digest, "assistant-tools", false).await;
    assert_eq!(offered(&writer).await, Vec::<String>::new());
    assert!(!call(&writer, "tools_add", json!({"title": "a"})).await.0);

    grant(&served.world, &served.digest, "assistant-tools", true).await;
    assert!(call(&writer, "tools_add", json!({"title": "b"})).await.0);

    let desired = format!("/admin/plugins/{APP}/component-desired");
    let (status, body) = served
        .world
        .admin_send("PUT", &desired, json!({ "enabled": false }))
        .await;
    assert_eq!(status, 302, "{body}");
    assert!(!call(&writer, "tools_add", json!({"title": "c"})).await.0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_agents_page_offers_each_app_and_keeps_the_choice() {
    let served = served().await;
    let app = &served.world.app;
    let member = &served.world.member;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud
        .files()
        .root(member.user.id)
        .await
        .expect("root")
        .node
        .id;
    let folder = cloud.files().create_dir(member.user.id, root, "docs").await;
    let folder = folder.expect("folder").node.id;
    let confirmed = json!({"identity": {"confirmed": acloud_base::secret::unix_now()}});

    app.get("/account/agents")
        .acting_as(member)
        .header("x-acloud-zone", "admin")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("apps.0.id", APP)
        .equals("apps.0.canWrite", true);
    let create = |chosen: &str| {
        let body = json!({"name": "Claude", "write": true, "folderIds": [folder], "days": 1,
            "apps": [{"id": chosen, "mayWrite": true}]});
        app.post("/account/agents")
            .acting_as(member)
            .with_session(confirmed.clone())
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(body)
    };

    assert_eq!(create("not-installed").await.status().as_u16(), 422);
    let created = create(APP).await;
    created.assert_created();
    assert_eq!(created.json()["token"]["apps"][0]["mayWrite"], json!(true));
}
