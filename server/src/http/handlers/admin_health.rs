use acloud_api::{HealthCheckView, HealthFact, HealthStatus};
use acloud_core::Cloud;
use acloud_core::health::{self, Check, Status};
use acloud_render::Protection;
use axum::http::HeaderMap;
use laravel::config::Section;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::config::CloudConfig;
use crate::http::Result;
use crate::services::component_runtime::ComponentRuntime;
use crate::services::store::language;
use crate::support::health as probes;
use crate::support::props::lazy_page;

fn view(check: &Check) -> HealthCheckView {
    HealthCheckView {
        id: check.id.to_owned(),
        status: match check.status {
            Status::Ok => HealthStatus::Ok,
            Status::Warning => HealthStatus::Warning,
            Status::Error => HealthStatus::Error,
        },
        facts: check
            .facts
            .iter()
            .map(|(key, value)| HealthFact {
                key: (*key).to_owned(),
                value: value.clone(),
            })
            .collect(),
    }
}

pub(crate) async fn show(
    cloud: Inject<Cloud>,
    cloud_config: Section<CloudConfig>,
    runtime: Inject<ComponentRuntime>,
    headers: HeaderMap,
) -> Result<Page> {
    let language = language::preferred(&headers, "en");
    Ok(inertia::render(
        "admin/Health",
        lazy_page(
            &["checks"],
            check_data(
                Cloud::clone(&cloud),
                cloud_config.data_dir.clone(),
                ComponentRuntime::clone(&runtime),
                language,
            ),
        ),
    ))
}

async fn check_data(
    cloud: Cloud,
    data_dir: std::path::PathBuf,
    runtime: ComponentRuntime,
    language: String,
) -> Result<Value> {
    let mut found = health::checks(&cloud, &data_dir).await;
    found.push(binary("renderer", acloud_render::child_program()));
    found.push(binary("extractor", acloud_extract::child_program()));
    found.push(compiler(runtime.compiler_problem().await));
    found.push(health::plugin_storage(&cloud).await);
    found.push(probes::sandbox(Protection::of_this_kernel()));
    found.extend(runtime.parts_checks(&language).await);
    found.push(probes::version());
    let checks: Vec<HealthCheckView> = found.iter().map(view).collect();

    Ok(json!({ "checks": checks }))
}

fn compiler(problem: Option<String>) -> Check {
    match problem {
        None => Check::new("compiler", Status::Ok, Vec::new()),
        Some(reason) => Check::new("compiler", Status::Warning, vec![("error", reason)]),
    }
}

fn binary<E: std::fmt::Display>(
    id: &'static str,
    program: std::result::Result<std::path::PathBuf, E>,
) -> Check {
    match program {
        Ok(path) => probes::binary(id, &path),
        Err(error) => Check::new(id, Status::Error, vec![("error", error.to_string())]),
    }
}
