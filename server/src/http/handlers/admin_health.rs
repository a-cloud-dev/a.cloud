use acloud_api::{HealthCheckView, HealthFact, HealthStatus};
use acloud_core::Cloud;
use acloud_core::health::{self, Check, Status};
use axum::http::HeaderMap;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::CloudConfig;
use crate::http::Result;
use crate::services::component_runtime::ComponentRuntime;
use crate::services::store::language;
use crate::support::health as probes;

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
    let mut found = health::checks(&cloud, &cloud_config.data_dir).await;
    found.push(binary("renderer", acloud_render::child_program()));
    found.push(binary("extractor", acloud_extract::child_program()));
    found.push(health::plugin_storage(&cloud).await);
    found.extend(runtime.parts_checks(&language).await);
    found.push(probes::version());
    let checks: Vec<HealthCheckView> = found.iter().map(view).collect();

    Ok(inertia::render("admin/Health", props! { checks }))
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
