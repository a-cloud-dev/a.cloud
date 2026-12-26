use std::sync::LazyLock;

const FRAGMENTS: [(&str, &str); 6] = [
    (
        "{{node_columns}}",
        include_str!("../../sql/fragments/node_columns.sql"),
    ),
    (
        "{{entry_plain}}",
        include_str!("../../sql/fragments/entry_plain.sql"),
    ),
    (
        "{{applicable}}",
        include_str!("../../sql/fragments/applicable.sql"),
    ),
    (
        "{{share_select}}",
        include_str!("../../sql/fragments/share_select.sql"),
    ),
    (
        "{{live_link}}",
        include_str!("../../sql/fragments/live_link.sql"),
    ),
    (
        "{{inside_link}}",
        include_str!("../../sql/fragments/inside_link.sql"),
    ),
];

const MAX_NESTING: usize = 4;

pub(crate) fn assemble(source: &str) -> String {
    let mut text = source.to_owned();
    for _ in 0..MAX_NESTING {
        if !text.contains("{{") {
            break;
        }
        text = FRAGMENTS
            .iter()
            .fold(text, |text, (placeholder, fragment)| {
                text.replace(placeholder, fragment.trim_end())
            });
    }
    text
}

macro_rules! query {
    ($name:ident, $file:literal) => {
        pub(crate) static $name: LazyLock<String> =
            LazyLock::new(|| assemble(include_str!(concat!("../../sql/files/", $file))));
    };
}

query!(USAGE, "usage.sql");
