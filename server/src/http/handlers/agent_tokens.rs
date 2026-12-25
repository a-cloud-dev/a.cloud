use acloud_api::{
    AgentAppChoice, AgentAppOption, AgentCallView, AgentFolderOption, AgentTokenView,
    CreatedAgentToken,
};
use acloud_core::Cloud;
use acloud_core::agents::{AgentApp, AgentCall, AgentToken, NewAgentToken, READ, WRITE};
use axum::Extension;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::handlers::plugin_api::caller;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::identity::confirm;
use crate::services::agent_tools::offering_apps;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;
use crate::support::props::lazy_page;

const CALLS_SHOWN: i64 = 50;

#[laravel::input]
#[serde(rename_all = "camelCase")]
pub struct ChosenApp {
    #[validate(required)]
    id: String,
    #[serde(default)]
    may_write: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewAgent {
    #[validate(required.message("required"), max_length(64).message("max_length::max"))]
    name: String,
    #[serde(default)]
    write: bool,
    folder_ids: Vec<i64>,
    #[serde(default)]
    apps: Vec<ChosenApp>,
    #[validate(min_value(1).message("min_value::min"), max_value(365).message("max_value::max"))]
    days: i64,
}

fn choice_view(app: &AgentApp, offered: &[AgentAppOption]) -> AgentAppChoice {
    let name = offered
        .iter()
        .find(|option| option.id == app.plugin)
        .map_or_else(|| app.plugin.clone(), |option| option.name.clone());
    AgentAppChoice {
        id: app.plugin.clone(),
        name,
        may_write: app.may_write,
    }
}

fn token_view(token: &AgentToken, offered: &[AgentAppOption]) -> AgentTokenView {
    let scopes = [(READ, "read"), (WRITE, "write")]
        .into_iter()
        .filter(|(bit, _)| token.scopes & bit != 0)
        .map(|(_, name)| name.to_owned())
        .collect();
    AgentTokenView {
        id: token.id,
        name: token.name.clone(),
        scopes,
        apps: token
            .apps
            .iter()
            .map(|app| choice_view(app, offered))
            .collect(),
        folders: token
            .folders
            .iter()
            .map(|folder| AgentFolderOption {
                id: folder.id,
                name: folder.name.clone(),
            })
            .collect(),
        created_at: token.created_at,
        expires_at: token.expires_at,
        last_used_at: token.last_used_at,
        revoked_at: token.revoked_at,
    }
}

fn call_view(call: &AgentCall) -> AgentCallView {
    AgentCallView {
        id: call.id,
        agent_name: call.agent_name.clone(),
        tool: call.tool.clone(),
        summary: call.summary.clone(),
        outcome: call.outcome.clone(),
        created_at: call.created_at,
    }
}

pub(crate) async fn index(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    runtime: Inject<ComponentRuntime>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/Agents",
        lazy_page(
            &["tokens", "calls", "folders", "apps", "endpoint"],
            agent_data(
                Cloud::clone(&cloud),
                ComponentRuntime::clone(&runtime),
                caller(&account, &zone),
                account.user.id,
            ),
        ),
    ))
}

async fn agent_data(
    cloud: Cloud,
    runtime: ComponentRuntime,
    caller: acloud_runtime::Caller,
    user: i64,
) -> Result<Value> {
    let apps = offering_apps(&runtime, &caller).await;
    let tokens: Vec<AgentTokenView> = cloud
        .agents
        .list(user)
        .await?
        .iter()
        .map(|token| token_view(token, &apps))
        .collect();
    let calls: Vec<AgentCallView> = cloud
        .agents
        .calls(user, CALLS_SHOWN)
        .await?
        .iter()
        .map(call_view)
        .collect();
    let root = cloud.files.root(user).await?;
    let folders: Vec<AgentFolderOption> = cloud
        .files
        .children(user, root.node.id)
        .await?
        .into_iter()
        .filter(|entry| entry.node.is_dir)
        .map(|entry| AgentFolderOption {
            id: entry.node.id,
            name: entry.name,
        })
        .collect();
    let endpoint = format!("{}/mcp", laravel::config().app.url.trim_end_matches('/'));

    Ok(
        json!({ "tokens": tokens, "calls": calls, "folders": folders, "apps": apps, "endpoint": endpoint }),
    )
}

pub(crate) async fn store(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    Extension(zone): Extension<ResolvedZone>,
    runtime: Inject<ComponentRuntime>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewAgent>,
) -> Result<Response> {
    confirm::require(&session)?;
    let scopes = READ | if input.write { WRITE } else { 0 };
    let offered = offering_apps(&runtime, &caller(&account, &zone)).await;
    let is_offered = |app: &ChosenApp| offered.iter().any(|option| option.id == app.id);
    if !input.apps.iter().all(is_offered) {
        return Err(Failure::invalid("apps", "this app offers no tools to you"));
    }
    let apps = input
        .apps
        .into_iter()
        .map(|app| AgentApp {
            plugin: app.id,
            may_write: app.may_write,
        })
        .collect();
    let new = NewAgentToken {
        apps,
        name: input.name,
        scopes,
        folder_ids: input.folder_ids,
        days: input.days,
    };
    let (token, secret) = cloud.agents.issue(account.user.id, new).await?;
    let created = CreatedAgentToken {
        token: token_view(&token, &offered),
        secret,
    };

    Ok((StatusCode::CREATED, Json(created)).into_response())
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params(id): Params<i64>,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    cloud.agents.revoke(account.user.id, id).await?;

    Ok(Redirect::back())
}
