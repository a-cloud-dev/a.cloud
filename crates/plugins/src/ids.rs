use crate::error::{PluginError, Result};

const LONGEST_ID: usize = 40;
pub(crate) const RESERVED_IDS: [&str; 10] = [
    "platform", "acloud", "core", "system", "files", "people", "ai", "admin", "account", "home",
];

pub(crate) fn require_own_id(id: &str) -> Result<()> {
    let refusal = if !valid_app_id(id) {
        format!("invalid plugin id `{id}`")
    } else if RESERVED_IDS.contains(&id) {
        format!("the id `{id}` belongs to a.cloud itself: choose another one")
    } else {
        return Ok(());
    };
    Err(PluginError::InvalidManifest(refusal))
}

pub fn is_free_id(id: &str) -> bool {
    require_own_id(id).is_ok()
}

fn valid_app_id(id: &str) -> bool {
    let is_word = |word: &str| {
        word.starts_with(|first: char| first.is_ascii_lowercase())
            && word
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    };
    id.len() <= LONGEST_ID && id.split('-').all(is_word)
}

pub(crate) fn valid_name(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

#[cfg(test)]
mod tests {
    use super::{LONGEST_ID, is_free_id};

    #[test]
    fn an_app_is_named_as_the_sdk_names_it() {
        let longest = "a".repeat(LONGEST_ID);
        for id in ["mail", "chain-tail", "mp3-player", &longest] {
            assert!(is_free_id(id), "{id}");
        }
        let too_long = "a".repeat(LONGEST_ID + 1);
        for id in [
            "",
            "Mail",
            "my_mail",
            "-mail",
            "mail-",
            "my--mail",
            "2do",
            "my-2do",
            "m\u{430}il",
            "../mail",
            "files",
            &too_long,
        ] {
            assert!(!is_free_id(id), "{id}");
        }
    }
}
