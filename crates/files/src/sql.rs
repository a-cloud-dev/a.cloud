const FRAGMENTS: [(&str, &str); 21] = [
    ("{{shares}}", include_str!("../sql/fragments/shares.sql")),
    ("{{share}}", include_str!("../sql/fragments/share.sql")),
    (
        "{{children}}",
        include_str!("../sql/fragments/children.sql"),
    ),
    (
        "{{below_link}}",
        include_str!("../sql/fragments/below_link.sql"),
    ),
    (
        "{{link_entry}}",
        include_str!("../sql/fragments/link_entry.sql"),
    ),
    (
        "{{live_link}}",
        include_str!("../sql/fragments/live_link.sql"),
    ),
    ("{{mounts}}", include_str!("../sql/fragments/mounts.sql")),
    ("{{parent}}", include_str!("../sql/fragments/parent.sql")),
    (
        "{{my_shares}}",
        include_str!("../sql/fragments/my_shares.sql"),
    ),
    (
        "{{entry_one}}",
        include_str!("../sql/fragments/entry_one.sql"),
    ),
    (
        "{{entry_many}}",
        include_str!("../sql/fragments/entry_many.sql"),
    ),
    ("{{entry}}", include_str!("../sql/fragments/entry.sql")),
    (
        "{{is_mount}}",
        include_str!("../sql/fragments/is_mount.sql"),
    ),
    (
        "{{applicable}}",
        include_str!("../sql/fragments/applicable.sql"),
    ),
    ("{{in_time}}", include_str!("../sql/fragments/in_time.sql")),
    ("{{held}}", include_str!("../sql/fragments/held.sql")),
    (
        "{{shown_owner}}",
        include_str!("../sql/fragments/shown_owner.sql"),
    ),
    ("{{sharer}}", include_str!("../sql/fragments/sharer.sql")),
    ("{{hidden}}", include_str!("../sql/fragments/hidden.sql")),
    ("{{waits}}", include_str!("../sql/fragments/waits.sql")),
    ("{{node}}", include_str!("../sql/fragments/node.sql")),
];

pub(crate) fn assembled(source: &str) -> String {
    FRAGMENTS
        .iter()
        .fold(source.to_owned(), |text, (placeholder, fragment)| {
            text.replace(placeholder, fragment.trim_end())
        })
}

macro_rules! query {
    ($name:ident, $file:literal) => {
        pub(crate) static $name: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
            $crate::sql::assembled(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/sql/",
                $file
            )))
        });
    };
}

pub(crate) use query;
