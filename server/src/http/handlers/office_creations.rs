use acloud_core::Cloud;
use acloud_office::{OfficeKind, blank_file};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::Account;
use crate::support::office as shared;
use crate::support::office_new::{create_file, default_name, with_extension};

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, Enum)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Document,
    Spreadsheet,
    Presentation,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NewOffice {
    #[validate(min_value(1).message("min_value::min"))]
    parent_id: Option<i64>,
    kind: Kind,
    #[validate(max_length(255).message("max_length::max"))]
    name: Option<String>,
    #[validate(max_length(64).message("max_length::max"))]
    template: Option<String>,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewOffice>,
) -> Result<Redirect> {
    let kind = match input.kind {
        Kind::Document => OfficeKind::Document,
        Kind::Spreadsheet => OfficeKind::Spreadsheet,
        Kind::Presentation => OfficeKind::Presentation,
    };
    if !shared::ENABLED.contains(&kind) {
        return Err(crate::http::Failure::invalid("kind", "unsupported_kind"));
    }
    let bytes = match input.template {
        Some(id) => crate::support::office_new::template_bytes(kind, &id)
            .ok_or_else(|| crate::http::Failure::invalid("template", "unknown_template"))?
            .to_vec(),
        None => blank_file(kind).map_err(|error| shared::failure(&error))?,
    };
    let requested = input.name.filter(|name| !name.trim().is_empty());
    let name = with_extension(
        requested.as_deref().unwrap_or_else(|| default_name(kind)),
        kind,
    );
    let parent_id = match input.parent_id {
        Some(id) => id,
        None => cloud.files.root(account.user.id).await?.node.id,
    };
    let entry = create_file(&cloud, account.user.id, parent_id, &name, bytes).await?;

    Ok(Redirect::to(format!("/office/{}", entry.node.id)))
}
