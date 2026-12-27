use std::collections::BTreeMap;

use acloud_api::{AiActionCard, AiBlock, AiImageAttachment, AiMetaPair, AiTold};
use acloud_base::audit::{Event, Outcome as AuditOutcome, note};
use acloud_core::Cloud;
use acloud_rights::zones::{TargetKind, TrustContext, ZoneSnapshot, decide};
use acloud_tools::{Caller, Refused, Who};
use serde_json::Value;

use crate::providers::ToolSpec;
use crate::settings::StoredAiSettings;
use crate::{drawing, finding};

pub struct Person<'a> {
    pub id: i64,
    pub name: &'a str,
}

pub struct Env<'a> {
    pub person: Person<'a>,
    pub key: Option<String>,
    pub cloud: &'a Cloud,
    pub snapshot: &'a ZoneSnapshot,
    pub trust: &'a TrustContext,
}

impl Env<'_> {
    pub fn caller(&self) -> Caller<'_> {
        Caller {
            cloud: self.cloud,
            who: Who::Person(self.person.id),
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

pub fn is_target_zone_allowed(env: &Env<'_>, app: &str) -> bool {
    if app == "home" {
        return true;
    }
    decide(env.snapshot, env.trust, TargetKind::App, app).is_allowed()
}

pub async fn allowed_specs(env: &Env<'_>, settings: &StoredAiSettings) -> Vec<ToolSpec> {
    drawing::ALL_SPECS
        .iter()
        .filter(|spec| {
            (spec.app == "home" || settings.is_app_allowed(&spec.app))
                && is_target_zone_allowed(env, &spec.app)
        })
        .cloned()
        .collect()
}

pub async fn resolve_spec(
    env: &Env<'_>,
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

pub async fn execute(env: &Env<'_>, name: &str, args: &Value) -> Result<ToolOutcome, Refused> {
    let result = dispatch(env, name, args).await;
    record_audit(env, name, result.is_ok()).await;
    result
}

async fn record_audit(env: &Env<'_>, tool: &str, ok: bool) {
    let event = Event {
        actor_id: Some(env.person.id),
        actor_name: env.person.name.to_owned(),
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

async fn dispatch(env: &Env<'_>, name: &str, args: &Value) -> Result<ToolOutcome, Refused> {
    match name {
        "search_suite" => finding::search_suite(env, args).await,
        "find_photos" => finding::find_photos(env, args).await,
        "render_visual_block" => drawing::render_visual_block(args),
        _ => Err(Refused::Invalid(format!("unknown tool {name}"))),
    }
}
