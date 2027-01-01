use std::sync::Arc;

use acloud_api::AgentAppOption;
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, OfferingApp};
use acloud_mcp::{AppRefusal, AppReply, AppTool, AppTools};
use acloud_plugins::{ToolAccess, ToolSection, package::check_tool_input};
use acloud_rights::zones::TrustContext;
use acloud_runtime::{Caller, Identity, Scope, TenantId, Zone};
use async_trait::async_trait;
use axum::http::request::Parts;
use laravel::Application;

use crate::services::component_runtime::{Engine, ToolFailure};

const MAX_ANSWER: usize = 64 * 1024;

struct InstalledTools {
    app: Application,
}

fn about_of(tool: &ToolSection) -> String {
    tool.about.get("en").cloned().unwrap_or_default()
}

fn tools_of(app: &OfferingApp) -> Vec<AppTool> {
    let declared: Vec<ToolSection> = app
        .manifest
        .get("tools")
        .and_then(|tools| serde_json::from_value(tools.clone()).ok())
        .unwrap_or_default();
    let name = app.manifest["name"].as_str().unwrap_or(&app.plugin);
    declared
        .into_iter()
        .filter_map(|tool| {
            Some(AppTool {
                app: app.plugin.clone(),
                app_name: name.to_owned(),
                about: about_of(&tool),
                writes: tool.access == ToolAccess::Write,
                schema: tool.schema?,
                tool: tool.name,
            })
        })
        .collect()
}

fn caller((user, key): (i64, i64), from: &Parts, read_only: bool) -> Option<Caller> {
    let trust = from.extensions.get::<TrustContext>()?;
    Some(Caller {
        scope: Scope::new(DEFAULT_COMPONENT_SCOPE),
        tenant: TenantId::new(DEFAULT_COMPONENT_SCOPE),
        zone: Zone::new(trust.zone_id.as_str()),
        identity: Identity::User(user.to_string().into()),
        read_only,
        is_guest: false,
        address: None,
        by_hand: None,
        agent_key: Some(key),
        is_unattended: false,
    })
}

fn refusal(failure: ToolFailure) -> AppRefusal {
    match failure {
        ToolFailure::Invalid(why) => AppRefusal::Invalid(why),
        ToolFailure::Denied => AppRefusal::Denied,
        ToolFailure::NotFound => AppRefusal::NotFound,
        ToolFailure::Failed(why) => AppRefusal::Failed(why),
    }
}

fn unavailable() -> AppRefusal {
    AppRefusal::Failed("the app is not available".to_owned())
}

#[async_trait]
impl AppTools for InstalledTools {
    async fn list(&self, agent: (i64, i64), from: &Parts) -> Vec<AppTool> {
        let Some(caller) = caller(agent, from, true) else {
            return Vec::new();
        };
        let runtime = self.app.resolve::<Engine>().await;
        let Ok(flight) = runtime.flight().await else {
            return Vec::new();
        };
        let found = self.app.scope(async || flight.offering_apps(&caller).await);
        match found.await {
            Ok(apps) => apps.iter().flat_map(tools_of).collect(),
            Err(_) => Vec::new(),
        }
    }

    async fn call(
        &self,
        agent: (i64, i64),
        from: &Parts,
        tool: &AppTool,
        input: String,
    ) -> Result<AppReply, AppRefusal> {
        check_tool_input(&tool.schema, &input).map_err(AppRefusal::Invalid)?;
        let caller = caller(agent, from, !tool.writes).ok_or_else(unavailable)?;
        let runtime = self.app.resolve::<Engine>().await;
        let flight = runtime.flight().await.map_err(|_| unavailable())?;
        let call = (tool.tool.clone(), input);
        let answer = self
            .app
            .scope(async || flight.call_tool(&tool.app, caller, call).await)
            .await
            .map_err(|_| unavailable())?
            .map_err(refusal)?;
        let size = answer.text.len() + answer.data.as_ref().map_or(0, String::len);
        if size > MAX_ANSWER {
            return Err(AppRefusal::Failed("the answer is too large".to_owned()));
        }
        Ok(AppReply {
            text: answer.text,
            data: answer.data,
        })
    }
}

fn option_of(app: &OfferingApp, logo: Option<String>) -> AgentAppOption {
    let can_write = tools_of(app).iter().any(|tool| tool.writes);
    AgentAppOption {
        id: app.plugin.clone(),
        name: app.manifest["name"]
            .as_str()
            .unwrap_or(&app.plugin)
            .to_owned(),
        logo,
        can_write,
        reads_all: Vec::new(),
    }
}

pub(crate) async fn offering_apps(runtime: &Engine, caller: &Caller) -> Vec<AgentAppOption> {
    let Ok(flight) = runtime.flight().await else {
        return Vec::new();
    };
    let apps = flight.offering_apps(caller).await.unwrap_or_default();
    let mut options = Vec::with_capacity(apps.len());
    for app in &apps {
        let logo = flight.logo_of(&app.plugin).await.ok().flatten();
        options.push(option_of(app, logo));
    }
    options
}

pub(crate) fn installed(app: &Application) -> Arc<dyn AppTools> {
    Arc::new(InstalledTools { app: app.clone() })
}
