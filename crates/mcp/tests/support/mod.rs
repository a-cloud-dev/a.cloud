#![expect(clippy::unwrap_used)]

use acloud_core::Cloud;
use acloud_core::agents::NewAgentToken;
use acloud_core::users::NewUser;
use rmcp::ClientServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientConfig, ContentBlock};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::Value;
use sqlx::PgPool;
use tokio::net::TcpListener;

pub struct Fixture {
    pub cloud: Cloud,
    pub user: i64,
    pub base: String,
    pub _data: tempfile::TempDir,
}

pub async fn start(pool: PgPool) -> Fixture {
    start_behind(pool, |router| router).await
}

pub async fn start_behind(pool: PgPool, layered: fn(axum::Router) -> axum::Router) -> Fixture {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::with_pool(pool, data.path()).unwrap();
    let user = cloud
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: "ann".to_owned(),
                display_name: "Ann".to_owned(),
                email: None,
                password: "correct horse battery".to_owned(),
                is_admin: true,
                quota_bytes: None,
            },
        )
        .await
        .unwrap()
        .id;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = layered(acloud_mcp::router(cloud.clone(), &base, None));
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    Fixture {
        cloud,
        user,
        base,
        _data: data,
    }
}

pub async fn put(cloud: &Cloud, user: i64, parent: i64, name: &str, body: &str) -> i64 {
    let chunks =
        futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(body.to_owned()))]);
    let blob = cloud.blobs.store(chunks, None, ()).await.unwrap().0;
    cloud
        .files()
        .put(
            user,
            acloud_core::testing::filing::Put::new(parent, name, blob),
        )
        .await
        .unwrap()
        .entry
        .node
        .id
}

pub async fn token(fixture: &Fixture, scopes: i32, folders: &[i64]) -> String {
    let new = NewAgentToken {
        apps: Vec::new(),
        name: "test agent".to_owned(),
        scopes,
        folder_ids: folders.to_vec(),
        days: 30,
    };
    fixture
        .cloud
        .agents
        .issue(fixture.user, new)
        .await
        .unwrap()
        .1
}

pub async fn connect(
    fixture: &Fixture,
    secret: &str,
) -> rmcp::service::RunningService<rmcp::RoleClient, ClientConfig> {
    let transport = StreamableHttpClientTransport::from_config(
        StreamableHttpClientTransportConfig::with_uri(format!("{}/mcp", fixture.base))
            .auth_header(secret),
    );
    ClientConfig::default()
        .serve_with_lifecycle(
            transport,
            rmcp::ClientLifecycleMode::Discover {
                preferred_versions: vec![rmcp::model::ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .unwrap()
}

pub async fn call(
    client: &rmcp::service::RunningService<rmcp::RoleClient, ClientConfig>,
    name: &'static str,
    arguments: Value,
) -> CallToolResult {
    let object = arguments.as_object().cloned().unwrap_or_default();
    client
        .call_tool(CallToolRequestParams::new(name).with_arguments(object))
        .await
        .unwrap()
}

pub fn text(result: &CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}
