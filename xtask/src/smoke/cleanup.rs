use super::steps::status_error;
use super::{Context, expect};
use crate::error::Result;
use serde_json::json;

const MARKER: &str = "xtask smoke";

pub fn clean_up(context: &mut Context) -> Result<()> {
    let folder = context.folder_id;
    let trashed = context.browser.visit(
        "POST",
        "/files/actions",
        &json!({"action": "trash", "ids": [folder]}),
    )?;
    expect(trashed.is_success_or_redirect(), || {
        status_error("POST /files/actions", &trashed)
    })?;
    let purged = context.browser.visit(
        "POST",
        "/files/actions",
        &json!({"action": "purge", "ids": [folder]}),
    )?;
    expect(purged.is_success_or_redirect(), || {
        status_error("POST /files/actions", &purged)
    })?;
    let page = context.browser.page("/account/apps")?.json()?;
    let ours: Vec<i64> = page["props"]["tokens"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|token| {
            token["name"]
                .as_str()
                .is_some_and(|name| name.contains(MARKER))
        })
        .filter_map(|token| token["id"].as_i64())
        .collect();
    for id in ours {
        let revoked =
            context
                .browser
                .visit("DELETE", &format!("/account/apps/{id}"), &json!({}))?;
        expect(revoked.is_success_or_redirect(), || {
            status_error("DELETE /account/apps/{id}", &revoked)
        })?;
    }

    Ok(())
}
