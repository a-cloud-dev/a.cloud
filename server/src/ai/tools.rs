use std::borrow::Cow;
use std::collections::BTreeMap;

use acloud_api::{AiActionCard, AiBlock, AiImageAttachment, AiMetaPair};
use acloud_core::Cloud;
use acloud_core::access::{TargetKind, TrustContext, ZoneSnapshot, decide};
use acloud_core::identity::{NewAuditEvent, Outcome as AuditOutcome};
use acloud_mail::web::WebMail;
use acloud_matrix::Matrix;
use acloud_plugins::PluginManager;
use serde_json::Value;

use crate::ai::plugin_blocks;
use crate::ai::providers::ToolSpec;
use crate::ai::settings::StoredAiSettings;
use crate::ai::{tools_files, tools_specs, tools_suite};
use crate::support::Account;

pub struct ToolEnv<'a> {
    pub account: &'a Account,
    pub cloud: &'a Cloud,
    pub webmail: &'a WebMail,
    pub matrix: &'a Matrix,
    pub plugins: &'a PluginManager,
    pub snapshot: &'a ZoneSnapshot,
    pub trust: &'a TrustContext,
}

pub struct ToolOutcome {
    pub summary: String,
    pub content: String,
    pub images: Vec<AiImageAttachment>,
    pub blocks: Vec<AiBlock>,
}

fn is_app_zone_allowed(env: &ToolEnv<'_>, app: &str) -> bool {
    if app == "home" {
        return true;
    }
    decide(env.snapshot, env.trust, TargetKind::App, app).is_allowed()
}

pub fn parse_plugin_tool(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_prefix("plugin__")?;
    let (plugin_id, tool_name) = rest.split_once("__")?;
    (!plugin_id.is_empty() && !tool_name.is_empty()).then_some((plugin_id, tool_name))
}

pub async fn allowed_specs(env: &ToolEnv<'_>, settings: &StoredAiSettings) -> Vec<ToolSpec> {
    let mut specs: Vec<ToolSpec> = tools_specs::ALL_SPECS
        .iter()
        .filter(|spec| {
            (spec.app == "home" || settings.is_app_allowed(&spec.app))
                && is_app_zone_allowed(env, &spec.app)
        })
        .cloned()
        .collect();
    if let Ok(manifests) = env.plugins.active_manifests().await {
        for (_, manifest) in manifests {
            if !decide(env.snapshot, env.trust, TargetKind::Plugin, &manifest.id).is_allowed() {
                continue;
            }
            let deps_ok = manifest
                .network
                .depends_on
                .iter()
                .all(|dep| decide(env.snapshot, env.trust, TargetKind::App, dep).is_allowed());
            if !deps_ok {
                continue;
            }
            for tool in manifest.contributes.ai_tools {
                specs.push(ToolSpec {
                    name: Cow::Owned(format!("plugin__{}__{}", manifest.id, tool.name)),
                    app: Cow::Owned(format!("plugin:{}", manifest.id)),
                    write: tool.write,
                    description: Cow::Owned(tool.description),
                    parameters: tool.parameters,
                });
            }
        }
    }
    specs
}

pub async fn resolve_spec(
    env: &ToolEnv<'_>,
    settings: &StoredAiSettings,
    name: &str,
) -> Option<ToolSpec> {
    allowed_specs(env, settings)
        .await
        .into_iter()
        .find(|spec| spec.name == name)
}

pub fn is_target_zone_allowed(env: &ToolEnv<'_>, app: &str) -> bool {
    if let Some(plugin_id) = app.strip_prefix("plugin:") {
        return decide(env.snapshot, env.trust, TargetKind::Plugin, plugin_id).is_allowed();
    }
    is_app_zone_allowed(env, app)
}

pub fn describe_pending(
    token: &str,
    name: &str,
    app: &str,
    args: &Value,
) -> (String, String, Option<AiBlock>) {
    let (title, summary, fields) = pending_fields(name, args);
    let preview = AiBlock::ActionPreview(AiActionCard {
        token: token.to_owned(),
        tool: name.to_owned(),
        app: app.to_owned(),
        title: title.clone(),
        summary: summary.clone(),
        fields,
    });
    (title, summary, Some(preview))
}

fn pending_fields(name: &str, args: &Value) -> (String, String, Vec<AiMetaPair>) {
    match name {
        "add_slide_image" => {
            let img = args["image_file_id"].as_i64().unwrap_or(0);
            let slide = args["slide_number"].as_i64().unwrap_or(1);
            let file = args["file_id"].as_i64().unwrap_or(0);
            (
                "Bild in Präsentation einfügen".to_owned(),
                format!("Datei #{img} → Folie {slide} von Präsentation #{file}"),
                vec![
                    pair("Präsentation", format!("#{file}")),
                    pair("Folie", slide.to_string()),
                    pair("Bild", format!("#{img}")),
                ],
            )
        }
        "send_mail" => {
            let to = args["to"].as_str().unwrap_or("");
            let subject = args["subject"].as_str().unwrap_or("");
            (
                "E-Mail senden".to_owned(),
                format!("An: {to} · Betreff: {subject}"),
                vec![
                    pair("An", to.to_owned()),
                    pair("Betreff", subject.to_owned()),
                ],
            )
        }
        "send_chat_message" => {
            let room = args["room_id"].as_str().unwrap_or("");
            let body: String = args["body"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(80)
                .collect();
            (
                "Chat-Nachricht senden".to_owned(),
                format!("Raum {room}: {body}"),
                vec![pair("Raum", room.to_owned()), pair("Nachricht", body)],
            )
        }
        "create_issue" => {
            let key = args["project_key"].as_str().unwrap_or("");
            let summary = args["summary"].as_str().unwrap_or("");
            (
                "Aufgabe erstellen".to_owned(),
                format!("[{key}] {summary}"),
                vec![
                    pair("Projekt", key.to_owned()),
                    pair("Titel", summary.to_owned()),
                ],
            )
        }
        _ => (
            name.to_owned(),
            args.to_string(),
            vec![pair("Tool", name.to_owned())],
        ),
    }
}

fn pair(label: &str, value: String) -> AiMetaPair {
    AiMetaPair {
        label: label.to_owned(),
        value,
    }
}

pub async fn execute(env: &ToolEnv<'_>, name: &str, args: &Value) -> Result<ToolOutcome, String> {
    let result = dispatch(env, name, args).await;
    record_audit(env, name, result.is_ok()).await;
    result
}

async fn record_audit(env: &ToolEnv<'_>, tool: &str, ok: bool) {
    let event = NewAuditEvent {
        actor_id: Some(env.account.user.id),
        actor_name: env.account.user.display_name.clone(),
        action: "ai.tool".to_owned(),
        outcome: if ok {
            AuditOutcome::Ok
        } else {
            AuditOutcome::Fail
        },
        object_type: "ai_assistant".to_owned(),
        object_id: tool.to_owned(),
        object_label: tool.to_owned(),
        ip: String::new(),
        user_agent: "ai".to_owned(),
        details: BTreeMap::new(),
    };
    let _ = env.cloud.identity.audit.record(event).await;
}

async fn dispatch(env: &ToolEnv<'_>, name: &str, args: &Value) -> Result<ToolOutcome, String> {
    if let Some((plugin_id, tool_name)) = parse_plugin_tool(name) {
        return dispatch_plugin_tool(env, plugin_id, tool_name, args).await;
    }
    match name {
        "search_suite" => tools_files::search_suite(env, args).await,
        "find_photos" => tools_files::find_photos(env, args).await,
        "inspect_office_file" => tools_files::inspect_office(env, args).await,
        "render_slide_preview" => tools_files::render_slide(env, args).await,
        "add_slide_image" => tools_files::add_slide_image(env, args).await,
        "render_visual_block" => tools_specs::render_visual_block(args),
        _ => tools_suite::dispatch_suite(env, name, args).await,
    }
}

async fn dispatch_plugin_tool(
    env: &ToolEnv<'_>,
    plugin_id: &str,
    tool_name: &str,
    args: &Value,
) -> Result<ToolOutcome, String> {
    let response = env
        .plugins
        .invoke(
            plugin_id,
            &format!("tool:{tool_name}"),
            args,
            Some("ai:tools"),
            env.snapshot,
            env.trust,
        )
        .await
        .map_err(|e| e.to_string())?;
    let blocks: Vec<AiBlock> = response
        .data
        .get("blocks")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let installed = env
        .cloud
        .plugins
        .get_plugin(plugin_id)
        .await
        .map_err(|e| e.to_string())?;
    let version = installed.map(|plugin| plugin.version).unwrap_or_default();
    let blocks = plugin_blocks::confine(plugin_id, &version, blocks);
    let summary = response
        .message
        .unwrap_or_else(|| format!("{plugin_id}:{tool_name}"));
    Ok(ToolOutcome {
        summary,
        content: response.data.to_string(),
        images: Vec::new(),
        blocks,
    })
}
