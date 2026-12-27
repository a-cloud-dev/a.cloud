use std::collections::BTreeMap;

use acloud_api::{AiActionCard, AiBlock, AiImageAttachment, AiMetaPair, AiTold};
use acloud_base::audit::{Event, Outcome as AuditOutcome, note};
use acloud_core::Cloud;
use acloud_rights::zones::{TargetKind, TrustContext, ZoneSnapshot, decide};
use acloud_tools::{Caller, Refused, Who};
use serde_json::Value;

use crate::ai::providers::ToolSpec;
use crate::ai::settings::StoredAiSettings;
use crate::ai::{tools_files, tools_specs};
use crate::support::Account;

pub struct ToolEnv<'a> {
    pub account: &'a Account,
    pub cloud: &'a Cloud,
    pub snapshot: &'a ZoneSnapshot,
    pub trust: &'a TrustContext,
}

impl ToolEnv<'_> {
    pub fn caller(&self) -> Caller<'_> {
        Caller {
            cloud: self.cloud,
            who: Who::Person(self.account.user.id),
            trust: Some(self.trust),
        }
    }
}

pub struct ToolOutcome {
    pub told: AiTold,
    pub content: String,
    pub images: Vec<AiImageAttachment>,
    pub blocks: Vec<AiBlock>,
}

pub fn is_target_zone_allowed(env: &ToolEnv<'_>, app: &str) -> bool {
    if app == "home" {
        return true;
    }
    decide(env.snapshot, env.trust, TargetKind::App, app).is_allowed()
}

pub async fn allowed_specs(env: &ToolEnv<'_>, settings: &StoredAiSettings) -> Vec<ToolSpec> {
    tools_specs::ALL_SPECS
        .iter()
        .filter(|spec| {
            (spec.app == "home" || settings.is_app_allowed(&spec.app))
                && is_target_zone_allowed(env, &spec.app)
        })
        .cloned()
        .collect()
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

pub fn describe_pending(
    token: &str,
    name: &str,
    app: &str,
    args: &Value,
) -> (String, String, Option<AiBlock>) {
    let title = name.to_owned();
    let summary = args.to_string();
    let fields = vec![AiMetaPair {
        label: "Tool".to_owned(),
        value: name.to_owned(),
    }];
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

pub async fn execute(env: &ToolEnv<'_>, name: &str, args: &Value) -> Result<ToolOutcome, Refused> {
    let result = dispatch(env, name, args).await;
    record_audit(env, name, result.is_ok()).await;
    result
}

async fn record_audit(env: &ToolEnv<'_>, tool: &str, ok: bool) {
    let event = Event {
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
    let _ = note(&env.cloud.base, event).await;
}

async fn dispatch(env: &ToolEnv<'_>, name: &str, args: &Value) -> Result<ToolOutcome, Refused> {
    match name {
        "search_suite" => tools_files::search_suite(env, args).await,
        "find_photos" => tools_files::find_photos(env, args).await,
        "render_visual_block" => tools_specs::render_visual_block(args),
        _ => Err(Refused::Invalid(format!("unknown tool {name}"))),
    }
}
