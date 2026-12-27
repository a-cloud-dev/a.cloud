use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};
use serde::Serialize;

use crate::work::Effect;

const MAX_NAME_BYTES: usize = 200;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_WRITTEN_BYTES: usize = 7000;

#[derive(Serialize)]
struct Written<'a> {
    name: &'a str,
    text: &'a str,
}

pub(crate) fn told_effect(name: &str, text: &str) -> CapabilityResult<Effect> {
    let invalid = |message: &str| Err(CapabilityError::Invalid(message.to_owned()));
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return invalid("a name to tell is 1 to 200 bytes");
    }
    if name.contains('\0') || text.contains('\0') {
        return invalid("news are text without zero bytes");
    }
    let payload = serde_json::json!(Written { name, text });
    if text.len() > MAX_TEXT_BYTES || payload.to_string().len() > MAX_WRITTEN_BYTES {
        return invalid("news are at most 4 KiB: store the rest and tell where it is");
    }
    Ok(Effect::new("tell", "tell", None, payload))
}
