use crate::markup::escape;

struct Language {
    line_comment: &'static str,
    quotes: &'static str,
    keywords: &'static [&'static str],
    has_types: bool,
}

const RUST: &[&str] = &[
    "as", "async", "await", "const", "crate", "else", "enum", "false", "fn", "for", "if", "impl",
    "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static",
    "struct", "super", "trait", "true", "type", "use", "where", "while",
];
const SCRIPT: &[&str] = &[
    "async",
    "await",
    "case",
    "const",
    "default",
    "else",
    "export",
    "false",
    "for",
    "from",
    "function",
    "if",
    "import",
    "in",
    "let",
    "new",
    "null",
    "of",
    "return",
    "switch",
    "true",
    "type",
    "undefined",
    "void",
    "while",
];
const WIT: &[&str] = &[
    "bool",
    "constructor",
    "enum",
    "export",
    "flags",
    "func",
    "import",
    "include",
    "interface",
    "list",
    "option",
    "package",
    "record",
    "resource",
    "result",
    "static",
    "string",
    "tuple",
    "type",
    "use",
    "variant",
    "world",
    "u8",
    "u16",
    "u32",
    "u64",
    "s32",
    "s64",
    "f64",
];
const PLAIN: &[&str] = &["false", "null", "true"];

fn language(name: &str) -> Option<Language> {
    let (line_comment, quotes, keywords, has_types) = match name {
        "rust" => ("//", "\"", RUST, true),
        "js" | "ts" | "tsx" => ("//", "\"'`", SCRIPT, true),
        "wit" => ("//", "\"", WIT, false),
        "json" => ("//", "\"", PLAIN, false),
        "sh" | "toml" | "yaml" => ("#", "\"'", PLAIN, false),
        _ => return None,
    };
    Some(Language {
        line_comment,
        quotes,
        keywords,
        has_types,
    })
}

pub fn coloured(text: &str, name: &str) -> String {
    let Some(language) = language(name) else {
        return escape(text);
    };
    let mut out = String::with_capacity(text.len() * 2);
    let mut rest = text;
    let mut before = '\n';
    while let Some(next) = rest.chars().next() {
        let (class, length) = token(rest, next, before, &language, name);
        let (piece, after) = rest.split_at(length.max(next.len_utf8()));
        if class.is_empty() {
            out.push_str(&escape(piece));
        } else {
            out.push_str(&format!("<b class=\"{class}\">{}</b>", escape(piece)));
        }
        before = piece.chars().next_back().unwrap_or(before);
        rest = after;
    }
    out
}

fn token(
    rest: &str,
    next: char,
    before: char,
    language: &Language,
    name: &str,
) -> (&'static str, usize) {
    let is_apart = !before.is_alphanumeric() && before != '_';
    let is_line_start = before == '\n';
    let line = rest.find('\n').unwrap_or(rest.len());
    if rest.starts_with(language.line_comment)
        && (before.is_whitespace() || language.line_comment == "//" && before != ':')
    {
        return ("c", line);
    }
    if rest.starts_with("#[") && name == "rust" || next == '[' && is_line_start && name == "toml" {
        return ("a", line);
    }
    if language.quotes.contains(next)
        && let Some(length) = quoted(rest, next)
    {
        return ("s", length);
    }
    if !(next.is_alphanumeric() && is_apart) {
        return ("", next.len_utf8());
    }
    let length = word(rest, name);
    let found = &rest[..length];
    if next.is_ascii_digit() {
        return ("n", length);
    }
    if language.keywords.contains(&found) {
        return ("k", length);
    }
    let is_key = name == "toml" && rest[length..].trim_start().starts_with('=');
    if is_key || language.has_types && next.is_uppercase() {
        return ("t", length);
    }
    ("", length)
}

fn word(rest: &str, name: &str) -> usize {
    let may_hyphen = matches!(name, "wit" | "sh" | "toml" | "yaml");
    rest.find(|one: char| !(one.is_alphanumeric() || one == '_' || may_hyphen && one == '-'))
        .unwrap_or(rest.len())
}

fn quoted(rest: &str, quote: char) -> Option<usize> {
    let triple: String = [quote; 3].iter().collect();
    if rest.starts_with(&triple) {
        return rest[3..].find(&triple).map(|at| at + 6);
    }
    let mut is_escaped = false;
    for (at, one) in rest.char_indices().skip(1) {
        match one {
            '\n' if quote != '`' => return None,
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            _ if one == quote => return Some(at + one.len_utf8()),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_a_line_get_their_colours() {
        let shown = coloured("#[get(\"/\")]\npub fn a() -> Note { 1 } // b", "rust");

        assert_eq!(
            shown,
            "<b class=\"a\">#[get(&quot;/&quot;)]</b>\n<b class=\"k\">pub</b> <b class=\"k\">fn</b> a() -&gt; <b class=\"t\">Note</b> { <b class=\"n\">1</b> } <b class=\"c\">// b</b>"
        );
    }

    #[test]
    fn an_apostrophe_in_a_text_and_an_address_open_nothing() {
        assert_eq!(coloured("<p>don't</p>", "tsx"), "&lt;p&gt;don't&lt;/p&gt;");
        assert_eq!(coloured("x https://a.b", "sh"), "x https://a.b");
    }

    #[test]
    fn a_language_nobody_named_stays_as_it_is() {
        assert_eq!(coloured("0 3 * * *", "cron"), "0 3 * * *");
    }
}
