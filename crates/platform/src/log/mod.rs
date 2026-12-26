pub(crate) mod wire;
use acloud_core::capabilities::Invocation;

const MAX_MESSAGE: usize = 2048;
const MAX_FIELDS: usize = 16;
const MAX_KEY: usize = 64;
const MAX_VALUE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub message: String,
    pub fields: String,
}

fn bounded(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for character in text.chars() {
        let is_hidden = character.is_control()
            || matches!(character, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        let escaped = if is_hidden {
            character.escape_unicode().to_string()
        } else {
            character.to_string()
        };
        if out.len() + escaped.len() > limit {
            out.push_str("...");
            break;
        }
        out.push_str(&escaped);
    }
    out
}

impl LogLine {
    pub fn new(message: &str, fields: &[(String, String)]) -> Self {
        let fields = fields
            .iter()
            .take(MAX_FIELDS)
            .map(|(key, value)| {
                format!("{}={:?}", bounded(key, MAX_KEY), bounded(value, MAX_VALUE))
            })
            .collect::<Vec<_>>()
            .join(" ");
        Self {
            message: bounded(message, MAX_MESSAGE),
            fields,
        }
    }

    pub fn write(&self, invocation: &Invocation, level: Level) {
        match level {
            Level::Debug => self.debug(invocation),
            Level::Info => self.info(invocation),
            Level::Warn => self.warn(invocation),
            Level::Error => self.error(invocation),
        }
    }
}

macro_rules! at_level {
    ($($name:ident),*) => {
        impl LogLine {
            $(fn $name(&self, invocation: &Invocation) {
                tracing::$name!(
                    target: "acloud::plugin",
                    plugin = invocation.plugin.as_str(),
                    digest = invocation.digest.as_str(),
                    tenant = invocation.tenant.as_str(),
                    generation = invocation.generation,
                    fields = %self.fields,
                    "{}",
                    self.message
                );
            })*
        }
    };
}

at_level!(debug, info, warn, error);

#[cfg(test)]
mod tests {
    use super::LogLine;

    #[test]
    fn control_characters_cannot_forge_a_line() {
        let line = LogLine::new(
            "ok\n2026 ERROR forged\u{1b}[31m\u{202e}",
            &[("a\r".into(), "b\n".into())],
        );

        assert!(!line.message.contains(['\n', '\u{1b}', '\u{202e}']));
        assert!(!line.fields.contains(['\n', '\r']));
    }

    #[test]
    fn lines_are_bounded() {
        let fields = vec![("k".to_owned(), "v".repeat(10_000)); 100];
        let line = LogLine::new(&"m".repeat(100_000), &fields);

        assert!(line.message.len() <= 2051);
        assert!(line.fields.len() < 16 * 400);
    }
}
