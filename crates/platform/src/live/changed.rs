use acloud_core::capabilities::CapabilityResult;
use serde_json::json;

use crate::notifications::{check_subjects, subjects};
use crate::work::Effect;

pub(crate) fn changed_effect(kind: &str, id: &str) -> CapabilityResult<Effect> {
    let about = [(kind.to_owned(), id.to_owned())];
    check_subjects(&about)?;
    let payload = json!({ "subject": subjects(&about)[0] });
    Ok(Effect::new("live", "live", None, payload))
}
